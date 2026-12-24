//! A map's tab: the map drawn by the engine's renderer into a picture of its own (`scene.rs`)
//! with the tools' overlays, its camera and its selection; beside it what the tool offers, the
//! Outliner (everything on the map) and the Inspector (the selected thing's form). One
//! [`MapView`] per open map; several can be shown side by side.
//!
//! Changes go through `editor-core` (`mapedit.rs`, `doc.rs`): the view only says what was
//! pressed where.

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use editor_core::build;
use editor_core::doc::MapDoc;
use editor_core::mapedit::{entity_kind, kind_ref, Brush, MapSnap, Snap, Spot};
use editor_core::schema::{self, Shape};
use editor_core::workspace::{Selection, ViewOpts};
use editor_core::Workspace;
use gfx::input::Input;
use gfx::prelude::{vec2, Color, Rect, Vec2};
use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::map::{CollisionOverride, Map, ZoneKind, ZoneShape};
use rustpg_engine::refactor::RefKind;
use rustpg_engine::render::{self, ground::GroundRenderer, lighting::LightPass, weather::WeatherFx};

use crate::buildtool::{BuildMode, BuildTool, RoofDraw};
use crate::scene::{zone_color, Look, Scene};
use crate::thumbs::Thumbs;

/// What the pointer does on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Terrain,
    Place,
    Build,
    Zones,
    Collision,
}

impl Tool {
    pub const ALL: [Tool; 6] = [Tool::Select, Tool::Terrain, Tool::Place, Tool::Build, Tool::Zones, Tool::Collision];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Terrain => "Terrain",
            Tool::Place => "Place",
            Tool::Build => "Build",
            Tool::Zones => "Zones",
            Tool::Collision => "Collision",
        }
    }

    fn key(self) -> egui::Key {
        match self {
            Tool::Select => egui::Key::V,
            Tool::Terrain => egui::Key::P,
            Tool::Place => egui::Key::N,
            Tool::Build => egui::Key::B,
            Tool::Zones => egui::Key::Z,
            Tool::Collision => egui::Key::C,
        }
    }

    fn help(self) -> &'static str {
        match self {
            Tool::Select => "Click something to select it, drag it to move it (scenery and zones: once they are selected); drag on empty ground to select what is inside. Shift or Ctrl+click adds to the selection.",
            Tool::Terrain => "Paint the ground with the material picked on the left. Shift erases, the right button picks the material under the pointer, [ and ] size the brush.",
            Tool::Place => "Pick what to put down on the left, then click the map: characters, objects, items, scenery, whole structures, scatter sets. Shift places off the grid, R turns it first.",
            Tool::Build => "Walls painted along the tiles, rooms, houses and roofs dragged as rectangles, doors and windows clicked into walls: pick what to build on the left.",
            Tool::Zones => "Drag a rectangle to make a zone of the kind picked on the left; drag a zone to move it, its corners to size it.",
            Tool::Collision => "Paint where nobody can walk: left button blocks tiles, Shift gives them back to the ground's own rule, right button opens them.",
        }
    }

    pub fn named(name: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(name))
    }

    /// The tools of map `map`: a structure's map has no zones (a structure can't hold any).
    pub fn offered(map: &str) -> impl Iterator<Item = Tool> {
        let structure = editor_core::structdoc::structure_of(map).is_some();
        Tool::ALL.into_iter().filter(move |t| !(structure && *t == Tool::Zones))
    }
}

/// How the Terrain tool paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundMode {
    Brush,
    Line,
    Rect,
    Circle,
    Ellipse,
    Smooth,
    Fill,
    /// The way a body of water runs (0.42): a drag along it sets it, a click picks the body for
    /// the panel's buttons.
    Water,
}

impl GroundMode {
    const ALL: [GroundMode; 8] = [GroundMode::Brush, GroundMode::Line, GroundMode::Rect, GroundMode::Circle, GroundMode::Ellipse, GroundMode::Smooth, GroundMode::Fill, GroundMode::Water];

    fn label(self) -> &'static str {
        match self {
            GroundMode::Brush => "Brush",
            GroundMode::Line => "Line",
            GroundMode::Rect => "Rectangle",
            GroundMode::Circle => "Circle",
            GroundMode::Ellipse => "Ellipse",
            GroundMode::Smooth => "Smooth",
            GroundMode::Fill => "Fill",
            GroundMode::Water => "Water's way",
        }
    }

    /// Its word in the script's `mapground` and the status line.
    fn word(self) -> &'static str {
        match self {
            GroundMode::Water => "water",
            GroundMode::Rect => "rect",
            m => m.label(),
        }
    }

    fn help(self) -> &'static str {
        match self {
            GroundMode::Brush => "Click or drag a brush: round, or square for straight edges",
            GroundMode::Line => "Drag from one end to the other: a road or a stream as wide as the brush",
            GroundMode::Rect => "Drag from one corner to the other: a filled rectangle (a floor, a carpet, a field)",
            GroundMode::Circle => "Drag from the middle out: a round pond, clearing or plaza, filled or a ring as wide as the brush (a path round it). Ctrl snaps it to tiles",
            GroundMode::Ellipse => "Drag from the middle to a corner: a long lake or an oval clearing, filled or a ring as wide as the brush. Ctrl snaps it to tiles",
            GroundMode::Smooth => "Drag over a painted edge: its steps and corners become curves, lone cells go (whatever the materials; no material needed)",
            GroundMode::Fill => "Click: the connected area of the same material (or of no ground)",
            GroundMode::Water => "Drag along a body of water the way it runs downstream (a brook, a river); click one to make it still (a pond: only the wind moves it) or let it find its own way (still when closed, else toward where it leaves the map)",
        }
    }

    /// A circle or an ellipse, dragged from its middle.
    fn round(self) -> bool {
        matches!(self, GroundMode::Circle | GroundMode::Ellipse)
    }

    pub fn named(name: &str) -> Option<GroundMode> {
        GroundMode::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(name) || m.word().eq_ignore_ascii_case(name))
    }
}

/// What the Select tool picks.
#[derive(Clone, Copy, Debug)]
pub struct Picks {
    pub things: bool,
    pub scenery: bool,
    pub zones: bool,
}

/// "1 character, object or item", "3 characters, objects and items": what is placed on a map.
fn things(n: usize) -> String {
    editor_core::words::counted(n, "character, object or item", "characters, objects and items")
}

/// A button that opens a menu, with a small triangle pointing down after its text so it reads
/// as a menu, not as a switch or a caption. `lit`: drawn as a switch that is on (something on
/// in the menu). Its name is its text alone.
pub fn menu_caret<R>(ui: &mut egui::Ui, text: &str, lit: bool, hover: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let button = egui::Button::new(text).right_text("   ").selected(lit);
    let (r, inner) = egui::containers::menu::MenuButton::from_button(button).ui(ui, add);
    let r = r.on_hover_text(hover);
    let s = ui.spacing().button_padding.x.max(4.0) * 0.6;
    let c = egui::pos2(r.rect.right() - ui.spacing().button_padding.x - s, r.rect.center().y + s * 0.15);
    let color = ui.style().interact_selectable(&r, lit).fg_stroke.color;
    ui.painter().add(egui::Shape::convex_polygon(vec![c + egui::vec2(-s, -s * 0.5), c + egui::vec2(s, -s * 0.5), c + egui::vec2(0.0, s * 0.6)], color, egui::Stroke::NONE));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    inner.map(|i| i.inner)
}

/// The parts of the map's bar that fold into a menu when it runs out of room, the least used
/// first: the switches of what is shown go into *Show*, the events graph and the zoom into *More*.
const FOLD_WEATHER: usize = 0;
const FOLD_BLOCKED: usize = 1;
const FOLD_ZONES: usize = 2;
const FOLD_GRID: usize = 3;
const FOLD_LIGHT: usize = 4;
const FOLD_GRAPH: usize = 5;
const FOLD_ZOOM: usize = 6;
const FOLDS: usize = 7;

/// How the map's bar fits its width: one line, its less used parts folded into menus one by
/// one while it is too wide (measured on the frames before), rather than wrapping.
#[derive(Default)]
struct BarFit {
    /// How many parts are folded (the first `fold` of the `FOLD_*` order).
    fold: usize,
    /// Each part's width when it was last shown.
    widths: [f32; FOLDS],
    /// Folded as far as it goes and still too wide: it wraps until there is this much room.
    wrap: Option<f32>,
}

enum Drag {
    Pan,
    /// The selection follows the pointer: each thing as it is now and where it was (entities
    /// and scenery: feet, zones: corner tile), where the press was against the first one's feet.
    /// `toggle`: pressed with Ctrl or Shift on one already selected: a click without a drag takes
    /// it out of the selection, a drag moves (snapped by the keys held, 0.42).
    Move { from: Vec2, grab: Vec2, origs: Vec<(Selection, Vec2)>, before: Box<MapSnap>, moved: bool, toggle: Option<Selection> },
    /// A box over what gets selected, from this pixel. `pick`: what a click without a drag
    /// selects (a zone or scenery under the press: they are picked by a click, so that a drag
    /// inside a big one still draws a box).
    Box { from: Vec2, pick: Option<Selection> },
    /// A new zone from this tile (`at`: the pixel); `pick` as for the box.
    NewZone { from: (i32, i32), at: Vec2, pick: Option<Selection> },
    /// A region of tiles selected from this tile (Alt+drag with the Select tool).
    Region { from: (i32, i32) },
    /// A zone's corner follows the pointer; `fixed` is the opposite corner (tile lines).
    Resize { uid: u32, fixed: (i32, i32), before: Box<MapSnap> },
    /// Collision painted tile by tile.
    Paint { last: (i32, i32), value: u8 },
    /// The ground's brush: where it was last, and the cells changed so far.
    Ground { last: Vec2, value: u8, cells: Vec<(i32, i32, u8)> },
    /// A line, a rectangle, a circle or an ellipse of ground from here, painted when the button
    /// goes up.
    GroundShape { from: Vec2, value: u8 },
    /// The smoothing brush: where it was last, and the cells it changed so far (x, y, old, new).
    Smooth { last: Vec2, changes: Vec<(i32, i32, u8, u8)> },
    /// A water's way dragged from here (the Terrain tool's *Water's way*).
    WaterWay { from: Vec2 },
    /// A row of scenery from here (props with a grid of their own: walls, fences).
    Row { from: Vec2 },
    /// A line of the prop being placed from here (*Along a line*, 0.43), put down when the button goes up; `at`: where
    /// the button went down on the screen (let go within a few pixels of it, it was a click: a corner).
    Along { from: Vec2, at: Vec2 },
    /// A scatter set brushed on: where the last dab was.
    Scatter { last: Vec2, before: Box<MapSnap> },
    /// A wall painted: the wall point it has reached (`None`: a straight line from `from`,
    /// built when the button goes up) and the pieces placed so far.
    Wall { last: Option<(i32, i32)>, from: Vec2, before: Box<MapSnap>, pieces: usize },
    /// A room, a house or a roof dragged as a rectangle from here.
    BuildRect { from: Vec2 },
    /// A roof's tiles marked (or cleared) one by one.
    RoofPaint { clearing: bool },
    /// A waypoint of the selected character's route or a stop of its schedule follows the
    /// pointer.
    Spot { uid: u32, spot: Spot, before: Box<MapSnap> },
}

/// What a map tab asks of the window.
pub enum Ask {
    OpenDef(RefKind, String),
    OpenMap(String),
    /// The map's events graph.
    Graph,
    /// *Test setup…*.
    TestSetup,
    New(RefKind),
    /// Play the game with the hero on this tile of this map; true: with the test setup.
    PlayHere((i32, i32), bool),
    /// Show where a definition is used.
    Usages(RefKind, String),
    /// Play with the hero on this tile and this event raised for the thing (`Selection::None`:
    /// the map itself); the last is what to say of it.
    Try((i32, i32), rustpg_engine::events::TriggerOn, Selection, Option<rustpg_engine::runtime::EventAt>, String),
}

/// What the window lends a map tab for a frame.
pub struct Parts<'a> {
    pub ws: &'a mut Workspace,
    pub rs: Option<&'a RenderState>,
    pub lists: &'a [(RefKind, Vec<(String, String)>)],
    pub thumbs: &'a mut Thumbs,
    pub show_all: bool,
    /// A transition zone waiting for its other side to be drawn on another map: (map, zone).
    pub link: &'a mut Option<(String, String)>,
    /// A cut-scene's moment on this map (its timeline is in view): where its actors are, what
    /// the camera frames.
    pub scrub: Option<&'a editor_core::cutscene::Preview>,
    /// The Library tab, whose pictures of the library's assets the Inspector's pickers show in
    /// their *From library…* lists (`None`: names only).
    pub library: Option<&'a mut crate::librarypage::LibraryPage>,
    /// How hard a selected encounter zone is for the party (`None`: not shown).
    pub encounter: Option<&'a mut crate::encounterblock::EncounterBlock>,
    pub asks: Vec<Ask>,
}

pub struct MapView {
    /// The picture the map is drawn into (made with the first drawing: none without a
    /// graphics adapter), and its size in pixels.
    screen: Option<gfx::Screen>,
    size: (u32, u32),
    input: Input,
    texture: Option<(crate::thumbs::Registered, (u32, u32))>,
    /// The world point in the middle and the zoom; `None` until the view was shown once.
    cam: Option<(Vec2, f32)>,
    pub sel: Vec<Selection>,
    pub tool: Tool,
    pub opts: ViewOpts,
    ground: GroundRenderer,
    light_pass: Option<LightPass>,
    weather_fx: WeatherFx,
    drag: Option<Drag>,
    /// The world point under the pointer while it is over the map.
    hover: Option<Vec2>,
    /// Where the view was shown last (window points): the script clicks by tile through it.
    rect: egui::Rect,
    ppp: f32,
    /// The Place tool's pick (a character, prop, item, structure or scatter set) and the
    /// list's filter and kind.
    pub place: Option<(RefKind, String)>,
    place_filter: String,
    place_kind: Option<RefKind>,
    /// Quarter turns of the scenery about to be placed, its layer (`None`: by the prop), and
    /// whether each is mirrored at random.
    place_turn: u8,
    /// Degrees beyond the quarter turns of what is about to be placed (a prop that turns freely:
    /// R turns it 15 degrees, Alt+R one; 0.42).
    place_angle: i16,
    /// The Inspector's position and angle while they are typed or dragged (the selection, its feet
    /// in pixels, its angle): taken when the field lets go, as one step.
    inspect_edit: Option<(Selection, [f32; 3])>,
    place_layer: Option<DecorLayer>,
    place_flip: bool,
    /// The Place tool's *Along a line* (0.43): a prop placed by dragging a line, each piece turned to it, `along_step`
    /// tiles apart at most (0: each piece's own length).
    pub place_along: bool,
    pub along_step: f32,
    /// *Along a line* by clicks (0.43): the corners clicked so far (world pixels, as clicked: `along_line` holds them to
    /// rows and columns for a prop that keeps quarter turns); a double click, Enter or `mapalong done` places the line (`along_done`), Esc cancels.
    pub along_corners: Vec<Vec2>,
    along_done: bool,
    /// The scatter brush's radius (world pixels), and what its dabs are told apart by.
    pub scatter_size: f32,
    seed: u64,
    /// The Terrain tool: the material (`None`: none picked yet, "" = erase), how it paints,
    /// the brush.
    pub material: Option<String>,
    pub ground_mode: GroundMode,
    pub brush: Brush,
    /// The Terrain tool's *Water's way*: a point in the body of water clicked last (world pixels),
    /// which the panel's buttons set the way of.
    pub water_at: Option<Vec2>,
    /// What the Select tool picks.
    pub picks: Picks,
    /// The layers shown: the painted ground, scenery, characters objects and items (what is
    /// hidden can't be picked either).
    pub layers: [bool; 3],
    /// The Zones tool's kind (a variant of `ZoneKind`).
    pub zone_kind: String,
    /// The Zones tool's new zones are round (the ellipse in the rectangle dragged).
    pub zone_round: bool,
    /// The Build tool's choices.
    pub build: BuildTool,
    outliner_filter: String,
    /// *Replace with…*: what the list is searched for.
    replace_filter: String,
    /// The character whose patrol route the map's clicks add waypoints to.
    pub route_edit: Option<u32>,
    /// The character whose daily schedule the map's clicks add stops to.
    pub stops_edit: Option<u32>,
    /// A cut-scene's moment to draw (given by the window each frame its timeline is in view).
    scrub: Option<editor_core::cutscene::Preview>,
    /// The Inspector's form holding something that can't be taken yet, and why.
    pending: Option<(Selection, serde_json::Value, String)>,
    /// A thing to bring into view with the next frame (true: centred on it).
    reveal: Option<(Selection, bool)>,
    /// The transition (map, zone) waiting for its other side that this map's Zones tool was
    /// readied for, once (`bar`).
    link_ready: Option<(String, String)>,
    /// *Save as structure*: the name typed, and whether the ground comes along.
    structure_name: String,
    structure_ground: bool,
    /// The tile the right button was last pressed on (the menu's *Play from here*).
    menu_tile: (i32, i32),
    /// The things under the last press, when the front one was selected already: a click
    /// without a drag goes on to the next.
    cycle: Option<Vec<Selection>>,
    /// Shift is held (the tools' previews show what it does).
    shift: bool,
    /// Ctrl is held (the Terrain tool's circles and ellipses snap to tiles).
    ctrl: bool,
    /// The Terrain tool's circles and ellipses are rings as wide as the brush (else filled).
    pub ground_ring: bool,
    /// Milliseconds the last frame's drawing took (CPU).
    pub draw_ms: f32,
    /// How the bar above the map fits its width.
    bar: BarFit,
    /// The Place tool's structure as a map of its own (with its margin), to be drawn as a ghost
    /// under the pointer: what it was made from (the id, a fingerprint of the definition), and
    /// the ground's renderer for it.
    ghost: Option<(String, u64, Map, GroundRenderer)>,
    /// A picture for an agent (`screenshot_map`): its grid is drawn plainly enough to count
    /// tiles by (the window's is faint, not to cover the map).
    plain_grid: bool,
}

impl Default for MapView {
    fn default() -> MapView {
        MapView {
            plain_grid: false,
            screen: None,
            size: (16, 16),
            input: Input::new(),
            texture: None,
            cam: None,
            sel: Vec::new(),
            tool: Tool::Select,
            opts: ViewOpts::default(),
            ground: {
                // (Painting the ground mends the water field block by block, beside the frame.)
                let mut g = GroundRenderer::new();
                g.mend_water();
                g
            },
            light_pass: None,
            weather_fx: WeatherFx::default(),
            drag: None,
            hover: None,
            rect: egui::Rect::NOTHING,
            ppp: 1.0,
            place: None,
            place_filter: String::new(),
            place_kind: None,
            place_turn: 0,
            place_angle: 0,
            inspect_edit: None,
            place_layer: None,
            place_flip: false,
            place_along: false,
            along_step: 0.0,
            along_corners: Vec::new(),
            along_done: false,
            scatter_size: 48.0,
            seed: 1,
            material: None,
            ground_mode: GroundMode::Brush,
            water_at: None,
            brush: Brush { size: 16.0, square: false, snap: false },
            picks: Picks { things: true, scenery: true, zones: true },
            layers: [true; 3],
            zone_kind: "Trigger".into(),
            zone_round: false,
            build: BuildTool::default(),
            outliner_filter: String::new(),
            replace_filter: String::new(),
            route_edit: None,
            stops_edit: None,
            scrub: None,
            pending: None,
            reveal: None,
            link_ready: None,
            structure_name: String::new(),
            structure_ground: true,
            menu_tile: (0, 0),
            cycle: None,
            shift: false,
            ctrl: false,
            ground_ring: false,
            draw_ms: 0.0,
            bar: BarFit::default(),
            ghost: None,
        }
    }
}

fn c32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, (c.a * 255.0) as u8)
}

/// How a body of water runs, in a sentence (the Terrain tool's *Water's way*).
fn water_way_said(way: Option<rustpg_engine::map::WaterFlow>) -> String {
    use rustpg_engine::map::WaterFlow;
    match way {
        None => "This water finds its own way: still when it reaches no edge of the map, else toward where it leaves the map".into(),
        Some(WaterFlow::Still) => "This water is still: only the wind moves it".into(),
        Some(WaterFlow::Toward(d)) => format!("This water runs toward {d:.0} degrees ({})", editor_core::mapedit::compass_word(d)),
    }
}

fn rect_of(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

/// The tiles from `a` to `b` (a painted line).
fn line(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    (0..=n).map(|k| (a.0 + ((b.0 - a.0) as f32 * k as f32 / n as f32).round() as i32, a.1 + ((b.1 - a.1) as f32 * k as f32 / n as f32).round() as i32)).collect()
}

/// The open map called `name` (the one being worked on, or one beside it).
fn doc_of<'a>(ws: &'a Workspace, name: &str) -> Option<&'a MapDoc> {
    ws.doc.as_ref().filter(|d| d.map.name == name).or_else(|| ws.parked.get(name))
}

/// What a scenery layer is called.
/// How a character's behaviour reads after "it" (the Inspector's note under a placed one's own).
/// What a placed thing's *+ Add* under *Its own, instead of the definition's* just made from
/// nothing starts as its definition's, where that has one: a chest's own container keeps the
/// definition's slots and the state it opens to, a merchant's own shop its stock.
fn own_from_definition(ws: &Workspace, kind: RefKind, id: &str, sections: schema::Sections, before: &serde_json::Value, value: &mut serde_json::Value) {
    let Some(def) = ws.def_value(kind, id) else { return };
    // (Not its behaviour: one of its own is there to differ, the wanderer standing still here.)
    let own = sections.iter().filter(|(title, _)| title.contains("own, instead")).flat_map(|(_, fields)| fields.split_whitespace().map(|f| f.trim_start_matches('~'))).filter(|f| *f != "behavior");
    for key in own {
        let added = before.get(key).is_none_or(serde_json::Value::is_null) && value.get(key).is_some_and(|v| !v.is_null());
        if let Some(theirs) = def.get(key).filter(|d| added && !d.is_null()) {
            value[key] = theirs.clone();
        }
    }
}

fn behaviour_words(b: &rustpg_engine::defs::Behavior) -> String {
    use rustpg_engine::defs::Behavior;
    match b {
        Behavior::Static => "stands still".into(),
        Behavior::Wander { radius } => format!("wanders up to {radius} tiles from its place"),
        Behavior::Chase { sight, .. } => format!("chases the player it sees within {sight} tiles"),
    }
}

/// The Place tool's word on a prop that hangs on walls (`build::hangs_on_wall`).
const WALL_HINT: &str = "Click a wall piece or a house's south or east wall, or the floor in front of it: it goes on the wall's face, in the middle of a piece, where clicked along a house (R: a north wall or a west wall, where a corner has both).";

/// The quarter turn after `turn` for what is about to be placed: a window that hangs on walls
/// goes from a north wall's (facing south) to a west wall's (facing east) and back.
fn next_turn(ws: &Workspace, place: Option<&(RefKind, String)>, turn: u8) -> u8 {
    match place {
        Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(build::hangs_on_wall) => {
            if turn == 3 {
                0
            } else {
                3
            }
        }
        _ => (turn + 1) % 4,
    }
}

fn layer_label(l: DecorLayer) -> &'static str {
    match l {
        DecorLayer::Flat => "On the ground",
        DecorLayer::Sorted => "Standing",
        DecorLayer::Above => "Above everyone",
    }
}

/// The name of the variant an enum's data is of (`"Spawn"`, `{"Portal": {…}}`).
fn variant_name(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => o.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

/// A zone on the map (world pixels): its rectangle, or a round one's ellipse, filled with `fill`
/// and outlined `width` wide in `line`.
/// The outline of what is selected on the map, and the frame of what is selected lying flat.
const SELECTED: Color = Color::new(1.0, 0.85, 0.2, 1.0);
/// The outline of what a click would select (the Select tool), and its frame lying flat.
const HOVERED: Color = Color::new(1.0, 1.0, 1.0, 0.85);

/// Whether placed thing `e` lies flat on the ground (a flat prop): not in the scene, so framed
/// rather than outlined.
fn lies_flat(scene: &Scene, e: &rustpg_engine::entity::EntityInstance) -> bool {
    e.kind == EntityKind::Prop && scene.db.prop(&e.def).is_some_and(|d| d.flat)
}

fn draw_zone(z: &rustpg_engine::map::Zone, ts: f32, fill: Option<Color>, width: f32, line: Color) {
    use gfx::prelude::*;
    let r = z.pixel_rect(ts);
    match z.shape {
        rustpg_engine::map::ZoneShape::Rectangle => {
            if let Some(f) = fill {
                draw_rectangle(r.x, r.y, r.w, r.h, f);
            }
            draw_rectangle_lines(r.x, r.y, r.w, r.h, width, line);
        }
        rustpg_engine::map::ZoneShape::Round => {
            let c = r.center();
            if let Some(f) = fill {
                draw_ellipse(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, f);
            }
            draw_ellipse_lines(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, width, line);
        }
    }
}

/// What a zone says about itself on the map.
fn zone_label(z: &rustpg_engine::map::Zone) -> String {
    match &z.kind {
        ZoneKind::Portal { target_map, target_spawn, .. } => format!("{} > {target_map}:{target_spawn}", z.name),
        ZoneKind::Transition { target_map, .. } if target_map.is_empty() => format!("{} (not linked)", z.name),
        ZoneKind::Transition { target_map, target_zone } => format!("{} <> {target_map}:{target_zone}", z.name),
        ZoneKind::Spawner { character, count, .. } => format!("{} [{count}x {character}]", z.name),
        ZoneKind::Encounter { monsters, difficulty, .. } => {
            let list: Vec<String> = monsters.iter().map(|m| if m.count > 1 { format!("{}x {}", m.count, m.character) } else { m.character.clone() }).collect();
            format!("{} [{}: {}]", z.name, difficulty.label(), list.join(", "))
        }
        ZoneKind::Drop { height_ft, .. } => format!("{} [drop {height_ft} ft]", z.name),
        ZoneKind::WorldExit { world, place } => format!("{} > world {world}:{place}", z.name),
        _ => z.name.clone(),
    }
}

/// Draws structure `def` half see-through with its own tiles' corner on tile `origin` of the
/// map being drawn: its ground, scenery and things as they would land (the Place tool's ghost).
/// The structure is made into a small map once (`structdoc::as_map`, as its own tab shows it)
/// and again only when its definition changes.
fn draw_ghost(cache: &mut Option<(String, u64, Map, GroundRenderer)>, scene: &Scene, def: &rustpg_engine::defs::StructureDef, origin: (i32, i32)) {
    use gfx::prelude::*;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{def:?}").hash(&mut h);
    let print = h.finish();
    if !cache.as_ref().is_some_and(|(id, p, ..)| *id == def.id && *p == print) {
        *cache = Some((def.id.clone(), print, editor_core::structdoc::as_map(def), GroundRenderer::new()));
    }
    let Some((_, _, map, ground)) = cache.as_mut() else { return };
    // The ghost's map seen from where its corner lands: the same view, moved.
    let ts = scene.ts();
    let m = editor_core::structdoc::MARGIN as i32;
    let shift = vec2((origin.0 - m) as f32 * ts, (origin.1 - m) as f32 * ts);
    let look = Look { center: scene.look.center - shift, ..scene.look };
    let ghost = Scene { db: scene.db, assets: scene.assets, look, hour: scene.hour, softness: scene.softness, whole_walls: scene.whole_walls, outlined: Default::default() };
    let tint = crate::scene::GHOST;
    set_camera(&look.ground());
    let view = look.visible();
    ground.draw(map, scene.db, scene.assets, view, tint);
    ghost.draw_objects(map, view, false, tint, false, &crate::scene::Hide::default(), &[]);
}

/// What an eye or a lock of the Outliner asks: these things, the lock (or the eye), set or not.
type MarkAsk = Option<(Vec<Selection>, bool, bool)>;

/// The Outliner's eye (`lock` false) or lock: drawn while it is set or the pointer is `near`
/// its row; named `name` for tests and screen readers. True when clicked.
fn mark_button(ui: &mut egui::Ui, lock: bool, on: bool, near: bool, name: &str) -> bool {
    let size = egui::vec2(16.0, ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let resp = resp.on_hover_text(if lock { "Locked: drawn, but a click on the map goes through it to what lies beneath (in this editor only)" } else { "Hidden: not drawn on the map and not clicked there (in this editor only)" });
    if on || near || resp.hovered() {
        let color = if on { ui.visuals().strong_text_color() } else if resp.hovered() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        let stroke = egui::Stroke::new(1.4, color);
        let c = rect.center();
        let painter = ui.painter();
        if lock {
            // A padlock: its body, and the shackle closed (locked) or lifted open.
            let body = egui::Rect::from_center_size(c + egui::vec2(0.0, 2.5), egui::vec2(10.0, 7.0));
            painter.rect_filled(body, 1.5, color);
            let lift = if on { 0.0 } else { 2.5 };
            let arch: Vec<egui::Pos2> = (0..=8).map(|k| {
                let a = std::f32::consts::PI * (1.0 + k as f32 / 8.0);
                c + egui::vec2(3.2 * a.cos(), -1.0 - lift + 3.5 * a.sin())
            }).collect();
            painter.add(egui::Shape::line(arch, stroke));
            // (Open: the right leg still in the body, the left one out of it.)
            painter.line_segment([c + egui::vec2(3.2, -1.0 - lift), c + egui::vec2(3.2, -1.0)], stroke);
        } else {
            // An eye: open while shown, struck through while hidden.
            let almond: Vec<egui::Pos2> = (0..16).map(|k| {
                let t = std::f32::consts::TAU * k as f32 / 16.0;
                c + egui::vec2(6.5 * t.cos(), 3.6 * t.sin() * (1.0 - 0.25 * t.cos().abs()))
            }).collect();
            painter.add(egui::Shape::closed_line(almond, stroke));
            painter.circle_filled(c, 1.8, color);
            if on {
                painter.line_segment([c + egui::vec2(-6.0, 5.0), c + egui::vec2(6.0, -5.0)], egui::Stroke::new(1.8, color));
            }
        }
    }
    resp.clicked()
}

/// A row of the Outliner: its eye, its lock and the thing's name (dimmed while hidden).
fn outliner_row(ui: &mut egui::Ui, label: &str, selected: bool, (hidden, locked): (bool, bool), sel: Selection, mark: &mut MarkAsk) -> egui::Response {
    ui.horizontal(|ui| {
        let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
        let near = ui.rect_contains_pointer(row);
        // (The name first, the eye and the lock at the row's right end: drawn only near the
        // pointer, before the name they left a wide gap after the group's fold arrow.)
        let text = if hidden { egui::RichText::new(label).weak() } else { egui::RichText::new(label) };
        let width = (ui.available_width() - MARKS_WIDTH).max(24.0);
        let resp = ui.scope(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Button::selectable(selected, text).truncate())
        }).inner;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(scroll_bar_room(ui));
            if mark_button(ui, true, locked, near, &format!("{} {label}", if locked { "Unlock" } else { "Lock" })) {
                *mark = Some((vec![sel], true, !locked));
            }
            if mark_button(ui, false, hidden, near, &format!("{} {label}", if hidden { "Show" } else { "Hide" })) {
                *mark = Some((vec![sel], false, !hidden));
            }
        });
        resp
    })
    .inner
}

/// How far to move `r` so it lies inside `within` (as far as it fits: wider than it, its left
/// edge is kept; taller, its top).
fn inside(r: egui::Rect, within: egui::Rect) -> egui::Vec2 {
    let axis = |lo: f32, hi: f32, min: f32, max: f32| if lo < min { min - lo } else if hi > max { (max - hi).max(min - lo) } else { 0.0 };
    egui::vec2(axis(r.min.x, r.max.x, within.min.x, within.max.x), axis(r.min.y, r.max.y, within.min.y, within.max.y))
}

/// The room the Outliner's eye and lock take at a row's right end.
const MARKS_WIDTH: f32 = 2.0 * 16.0 + 3.0 * 4.0 + 14.0;

/// What the list's scroll bar covers at the right end of a row (floating, it would take the
/// lock's clicks).
fn scroll_bar_room(ui: &egui::Ui) -> f32 {
    let s = &ui.spacing().scroll;
    s.bar_width + s.bar_outer_margin
}

/// Whether a placed thing gives light in the state it is placed in (as `Scene::lights` finds it).
pub fn gives_light(db: &rustpg_engine::defs::Database, e: &rustpg_engine::entity::EntityInstance) -> bool {
    e.light.is_some()
        || match e.kind {
            EntityKind::Prop => db.prop(&e.def).is_some_and(|d| d.state_light(d.state_index(&e.state).unwrap_or(0)).is_some()),
            EntityKind::Character => db.character(&e.def).is_some_and(|d| d.light.is_some()),
            EntityKind::Item => db.item(&e.def).is_some_and(|d| d.light.is_some()),
        }
}

/// The scenery of a map that gives light, by what it is: one piece of each and how many.
pub fn scenery_lights(db: &rustpg_engine::defs::Database, map: &rustpg_engine::map::Map) -> Vec<(Decor, usize)> {
    let mut by: std::collections::BTreeMap<u16, (Decor, usize)> = std::collections::BTreeMap::new();
    for d in &map.decor {
        if map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| p.state_light(d.state_index()).is_some()) {
            by.entry(d.def).or_insert((*d, 0)).1 += 1;
        }
    }
    by.into_values().collect()
}

/// A group of the Outliner (Characters, Scenery, Zones…) with an eye and a lock for all its
/// rows (`all`: one of each); `force_open` while the list is searched.
#[allow(clippy::too_many_arguments)]
fn outliner_group(ui: &mut egui::Ui, id: &str, title: &str, default_open: bool, force_open: bool, all: &[Selection], marks: &dyn Fn(&Selection) -> (bool, bool), mark: &mut MarkAsk, body: impl FnOnce(&mut egui::Ui, &mut MarkAsk)) {
    use egui::collapsing_header::CollapsingState;
    let cid = ui.make_persistent_id(("outliner group", id));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), cid, default_open);
    if force_open {
        state.set_open(true);
    }
    let (all_hidden, all_locked) = (all.iter().all(|s| marks(s).0), all.iter().all(|s| marks(s).1));
    let (mut toggle, mut asked): (bool, MarkAsk) = (false, None);
    let (triangle, _, shown) = state
        .show_header(ui, |ui| {
            let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
            let near = ui.rect_contains_pointer(row);
            toggle = ui.add(egui::Label::new(title).selectable(false).sense(egui::Sense::click())).clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(scroll_bar_room(ui));
                if mark_button(ui, true, all_locked, near, &format!("{} all {id}", if all_locked { "Unlock" } else { "Lock" })) {
                    asked = Some((all.to_vec(), true, !all_locked));
                }
                if mark_button(ui, false, all_hidden, near, &format!("{} all {id}", if all_hidden { "Show" } else { "Hide" })) {
                    asked = Some((all.to_vec(), false, !all_hidden));
                }
            });
        })
        .body(|ui| body(ui, mark));
    crate::form::name_toggle(&triangle, shown.is_some(), id);
    if asked.is_some() {
        *mark = asked;
    }
    if toggle {
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), cid, default_open);
        state.toggle(ui);
        state.store(ui.ctx());
    }
}

/// The kind of zone a script calls `said`, as its file names it: `Fishing spot` (the panel's
/// words, in any case) is `FishingSpot`. What is no kind stays as it is, and is said when a zone
/// is drawn.
pub fn zone_kind_named(said: &str) -> String {
    match schema::zone().at("/kind").map(|n| n.shape()) {
        Some(Shape::Choice(variants)) => variants.iter().find(|v| v.name == said || schema::variant_label(v.name).eq_ignore_ascii_case(said)).map(|v| v.name.to_string()),
        _ => None,
    }
    .unwrap_or_else(|| said.to_string())
}

impl MapView {
    /// `map=… tool=… sel=… zoom=… at=X,Y … parallax=on|off:N` for the script's `status` (`at`:
    /// the tile in the middle of the view; `parallax`: whether the map's N parallax layers are
    /// drawn).
    pub fn status(&self, ws: &Workspace, name: &str) -> String {
        let sel: Vec<String> = self.sel.iter().map(|s| match s {
            Selection::Entity(u) => format!("e{u}"),
            Selection::Zone(u) => format!("z{u}"),
            Selection::Scenery(d) => format!("s{},{}", d.x, d.y),
            Selection::Region((x, y, w, h)) => format!("r{x},{y}:{w}x{h}"),
            _ => "-".into(),
        }).collect();
        // (Where the selection stands and how it is turned, 0.42: feet in pixels, degrees in all.)
        let placed: Vec<String> = self.sel.iter().filter(|s| matches!(s, Selection::Entity(_) | Selection::Scenery(_))).filter_map(|s| {
            let at = ws.feet_of(*s)?;
            Some(format!("{},{}@{}{}", at.x, at.y, ws.degrees_of(*s).unwrap_or(0), if ws.turns_freely(*s) { "" } else { "q" }))
        }).collect();
        let (e, z, d) = doc_of(ws, name).map_or((0, 0, 0), |d| (d.map.entities.len(), d.map.zones.len(), d.map.decor.len()));
        let size = doc_of(ws, name).map_or("-".to_string(), |d| format!("{}x{}", d.map.width, d.map.height));
        let place = self.place.as_ref().map_or("-".to_string(), |(_, id)| id.clone());
        let mut along = match (self.place_along, self.along_step) {
            (false, _) => "off".to_string(),
            (true, s) if s <= 0.0 => "on:own".to_string(),
            (true, s) => format!("on:{s}"),
        };
        if !self.along_corners.is_empty() {
            along += &format!(":corners{}", self.along_corners.len());
        }
        let ts = ws.ts();
        let ground = format!("{}:{}:{}{}{}", match self.material.as_deref() {
            None => "-",
            Some("") => "erase",
            Some(m) => m,
        }, self.ground_mode.word().to_lowercase(), self.brush.size * 2.0 / ws.ts(), if self.brush.square { ":square" } else { "" }, if self.brush.snap { ":snap" } else { "" }) + if self.ground_ring { ":ring" } else { "" };
        let (hidden, locked) = doc_of(ws, name).map_or((0, 0), |d| (ws.view_marks(name, false).count(&d.map), ws.view_marks(name, true).count(&d.map)));
        let parallax = format!("{}:{}", if self.opts.parallax { "on" } else { "off" }, doc_of(ws, name).map_or(0, |d| d.map.parallax.len()));
        format!("map={name} size={size} tool={} sel=[{}] placed=[{}] turn={} entities={e} zones={z} decor={d} zoom={:.2} at={} place={place} along={along} zonekind={}{} ground={ground} build={} route={} stops={} hidden={hidden} locked={locked} parallax={parallax} walls={} canvas_ms={:.1}", self.tool.label().to_lowercase(), sel.join(","), placed.join(","), rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle), self.cam.map_or(0.0, |c| c.1), self.cam.map_or("-".to_string(), |(c, _)| format!("{:.1},{:.1}", c.x / ts - 0.5, c.y / ts - 0.5)), self.zone_kind, if self.zone_round { ":round" } else { "" }, self.build.status(), self.route_edit.map_or("-".to_string(), |u| format!("e{u}")), self.stops_edit.map_or("-".to_string(), |u| format!("e{u}")), if self.opts.whole_walls { "whole" } else { "low" }, self.draw_ms)
    }

    /// Selects a thing and brings it into view (a search hit, a problem's place).
    pub fn select(&mut self, sel: Selection) {
        self.sel = vec![sel];
        self.reveal = Some((sel, false));
    }

    /// Selects `sel` and looks at it: the view centred on it (zoomed in to at least 80 % when
    /// it was further out), whether it was in view or not. A thing gone to from elsewhere (the
    /// Play tab's *Inspect*, Go to anything, a problem, a usage).
    pub fn go_to(&mut self, sel: Selection) {
        self.sel = vec![sel];
        self.reveal = Some((sel, true));
    }

    /// The world point in the middle of the view.
    pub fn center(&self) -> Vec2 {
        self.cam.map_or(Vec2::ZERO, |c| c.0)
    }

    /// Looks at world point `center` at `zoom` (the script's `mapview`).
    pub fn look_at(&mut self, center: Vec2, zoom: f32) {
        self.cam = Some((center, zoom.clamp(0.02, 16.0)));
    }

    fn look(&self) -> Look {
        let (center, zoom) = self.cam.unwrap_or((Vec2::ZERO, 1.0));
        Look { center, zoom, screen: vec2(self.size.0 as f32, self.size.1 as f32) }
    }

    /// The window position (points) showing the middle of tile `(x, y)` (fractions allowed):
    /// where the script's `mapclick` clicks.
    /// Whether the map has been drawn in the window (its tab shown): only then has a tile a place there.
    pub fn shown(&self) -> bool {
        self.rect.width() > 0.0 && self.rect.height() > 0.0
    }

    pub fn window_pos(&self, ts: f32, x: f32, y: f32) -> egui::Pos2 {
        let s = self.look().to_screen(vec2((x + 0.5) * ts, (y + 0.5) * ts));
        self.rect.min + egui::vec2(s.x, s.y) / self.ppp
    }

    fn to_points(&self, px: Vec2) -> egui::Pos2 {
        self.rect.min + egui::vec2(px.x, px.y) / self.ppp
    }

    /// The whole tab.
    pub fn show(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        if doc_of(p.ws, name).is_none() {
            ui.weak(format!("Map \"{name}\" isn't open."));
            if p.ws.maps.iter().any(|m| m == name) && ui.button("Open it").clicked() {
                p.ws.open_map(name);
            }
            return;
        }
        // What a command selected on this map (what it placed, pasted, moved…) is the view's
        // selection now: the view writes its own into the workspace every frame.
        if p.ws.picked.as_ref().is_some_and(|(m, _)| m == name) {
            self.sel = p.ws.picked.take().map(|(_, s)| s).unwrap_or_default();
        }
        // Things that went away (undone, deleted elsewhere) leave the selection.
        if let Some(doc) = doc_of(p.ws, name) {
            self.sel.retain(|s| match s {
                Selection::Entity(u) => doc.map.entity(*u).is_some(),
                Selection::Zone(u) => doc.map.zones.iter().any(|z| z.uid == *u),
                Selection::Scenery(d) => doc.map.decor.contains(d),
                // (A region of tiles stays while it lies on the map: a resize may cut it off.)
                Selection::Region((x, y, w, h)) => x + w <= doc.map.width && y + h <= doc.map.height,
                _ => false,
            });
        }
        if self.route_edit.is_some_and(|uid| self.sel != [Selection::Entity(uid)] || self.tool != Tool::Select) {
            self.route_edit = None;
        }
        if self.stops_edit.is_some_and(|uid| self.sel != [Selection::Entity(uid)] || self.tool != Tool::Select) {
            self.stops_edit = None;
        }
        egui::Panel::top(egui::Id::unique(("map bar", name))).show(ui, |ui| self.bar(ui, p, name));
        egui::Panel::right(egui::Id::unique(("map side", name))).default_size(350.0).resizable(true).show(ui, |ui| self.side(ui, p, name));
        if self.tool != Tool::Select {
            egui::Panel::left(egui::Id::unique(("map tool", name))).default_size(210.0).resizable(true).show(ui, |ui| self.tool_panel(ui, p));
        }
        if std::mem::take(&mut self.build.make) {
            p.ws.open_map(name);
            self.build_marked(p);
        }
        self.scrub = p.scrub.map(|s| editor_core::cutscene::Preview { actors: s.actors.clone(), camera: s.camera });
        self.canvas(ui, p, name);
        if p.ws.doc.as_ref().is_some_and(|d| d.map.name == name) {
            p.ws.sel = self.sel.first().copied().unwrap_or_default();
        }
    }

    /// The bar above the map: one line while it fits; when it doesn't, its less used parts fold
    /// into the *Show* and *More* menus (`BarFit`), and only with everything folded it wraps.
    fn bar(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let room = ui.available_width();
        let line = if self.bar.wrap.is_some() { ui.horizontal_wrapped(|ui| self.bar_line(ui, p, name)) } else { ui.horizontal(|ui| self.bar_line(ui, p, name)) };
        let used = line.response.rect.width();
        let fit = &mut self.bar;
        let before = (fit.fold, fit.wrap);
        match fit.wrap {
            Some(need) => {
                if room >= need {
                    fit.wrap = None;
                }
            }
            None if used > room + 0.5 => {
                if fit.fold < FOLDS {
                    fit.fold += 1;
                } else {
                    fit.wrap = Some(used);
                }
            }
            // (Unfolded when the part had room the last time it was shown, with some to spare:
            // a menu button that goes away and comes back would otherwise flicker.)
            None if fit.fold > 0 && used + fit.widths[fit.fold - 1] + 12.0 <= room => fit.fold -= 1,
            None => {}
        }
        if (fit.fold, fit.wrap) != before {
            ui.ctx().request_repaint();
        }
    }

    fn bar_line(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let fold = self.bar.fold;
        let folded = |k: usize| k < fold;
        // Each part shown in line: how wide it was.
        let mut widths = self.bar.widths;
        let mut part = |ui: &mut egui::Ui, k: usize, add: &mut dyn FnMut(&mut egui::Ui)| {
            if !folded(k) {
                let x = ui.cursor().left();
                add(ui);
                widths[k] = ui.cursor().left() - x;
            }
        };
        for t in Tool::offered(name) {
            let r = ui.selectable_label(self.tool == t, t.label()).on_hover_text(format!("{} ({})", t.help(), t.key().name()));
            crate::tourpanel::mark(ui, &format!("tool:{}", t.label()), r.rect);
            if r.clicked() {
                self.tool = t;
            }
        }
        if self.tool == Tool::Select {
            ui.separator();
            ui.menu_button("Picks", |ui| {
                ui.checkbox(&mut self.picks.things, "Characters, objects and items");
                ui.checkbox(&mut self.picks.scenery, "Scenery").on_hover_text("Trees, walls, buildings and everything else that only stands there");
                ui.checkbox(&mut self.picks.zones, "Zones").on_hover_text("Where zone areas are shown");
            })
            .response
            .on_hover_text("What clicks and boxes select");
        }
        ui.separator();
        ui.menu_button("Layers", |ui| {
            ui.checkbox(&mut self.layers[0], "The painted ground");
            ui.checkbox(&mut self.layers[1], "Scenery");
            ui.checkbox(&mut self.layers[2], "Characters, objects and items");
            ui.separator();
            // (The same switches as the bar's Light and Weather: one place to find every layer.)
            ui.checkbox(&mut self.opts.lighting, "Light and darkness").on_hover_text("The map's darkness at the hour and the light of its lamps, fires and torches (a lamp hidden in the Outliner gives none)");
            if self.opts.lighting {
                ui.add(egui::Slider::new(&mut self.opts.hour, 0.0..=24.0).fixed_decimals(0).suffix(" h")).on_hover_text("The hour of the day shown (also the states of props that follow the clock: windows by day, at dusk, at night)");
            }
            ui.checkbox(&mut self.opts.weather, "Fog and weather").on_hover_text("The map's fog, rain or snow, as the game shows it");
            ui.checkbox(&mut self.opts.parallax, "Parallax layers").on_hover_text("The map's pictures behind it and over it that move slower or faster than the map (its settings' Parallax), as the game draws them");
            ui.checkbox(&mut self.opts.whole_walls, "Walls whole").on_hover_text("Inside a building (a map lit Indoors) the near walls of its rooms are drawn whole, to build them; off, they are low as the game draws them, and the windows on them aren't drawn");
        })
        .response
        .on_hover_text("What of the map is drawn; what is hidden can't be picked either");
        const GRID: &str = "The tiles' lines (G)";
        const ZONES: &str = "Zones and their names";
        const BLOCKED: &str = "Where nobody can walk: red = blocked, yellow = low (water), green = opened by hand; a thick orange line on a tile's side = a thin wall (the tile is walked, the step across it isn't)";
        const LIGHT: &str = "The map's darkness and lights at the hour beside it, and the states props show then";
        const WEATHER: &str = "The map's weather";
        let opts = &mut self.opts;
        let hour = |ui: &mut egui::Ui, hour: &mut f32| {
            ui.add(egui::Slider::new(hour, 0.0..=24.0).fixed_decimals(0).suffix(" h")).on_hover_text("The hour of the day shown (also the states of props that follow the clock: windows by day, at dusk, at night)");
        };
        if fold == 0 {
            ui.weak("Show");
        } else {
            // What doesn't fit on the line: the same switches, in a menu that looks like one (a
            // plain "Show" button read as a caption: the walkthrough's tester never opened it),
            // lit while a switch in it is on, its hover naming what is inside.
            let inside: Vec<&str> = [(FOLD_GRID, "Grid"), (FOLD_ZONES, "Zone areas"), (FOLD_BLOCKED, "Blocked tiles"), (FOLD_LIGHT, "Light"), (FOLD_WEATHER, "Weather")].into_iter().filter(|(k, _)| folded(*k)).map(|(_, w)| w).collect();
            let lit = (folded(FOLD_GRID) && opts.grid) || (folded(FOLD_ZONES) && opts.zones) || (folded(FOLD_BLOCKED) && opts.collision) || (folded(FOLD_LIGHT) && opts.lighting) || (folded(FOLD_WEATHER) && opts.weather);
            menu_caret(ui, "Show", lit, &format!("What is drawn over the map. In here, for want of room on the bar: {}", inside.join(", ")), |ui| {
                if folded(FOLD_GRID) {
                    ui.checkbox(&mut opts.grid, "Grid").on_hover_text(GRID);
                }
                if folded(FOLD_ZONES) {
                    ui.checkbox(&mut opts.zones, "Zone areas").on_hover_text(ZONES);
                }
                if folded(FOLD_BLOCKED) {
                    ui.checkbox(&mut opts.collision, "Blocked tiles").on_hover_text(BLOCKED);
                }
                if folded(FOLD_LIGHT) {
                    ui.checkbox(&mut opts.lighting, "Light").on_hover_text(LIGHT);
                    if opts.lighting {
                        hour(ui, &mut opts.hour);
                    }
                }
                if folded(FOLD_WEATHER) {
                    ui.checkbox(&mut opts.weather, "Weather").on_hover_text(WEATHER);
                }
            });
        }
        part(ui, FOLD_GRID, &mut |ui| {
            ui.toggle_value(&mut opts.grid, "Grid").on_hover_text(GRID);
        });
        part(ui, FOLD_ZONES, &mut |ui| {
            ui.toggle_value(&mut opts.zones, "Zone areas").on_hover_text(ZONES);
        });
        part(ui, FOLD_BLOCKED, &mut |ui| {
            ui.toggle_value(&mut opts.collision, "Blocked tiles").on_hover_text(BLOCKED);
        });
        part(ui, FOLD_LIGHT, &mut |ui| {
            ui.toggle_value(&mut opts.lighting, "Light").on_hover_text(LIGHT);
            if opts.lighting {
                hour(ui, &mut opts.hour);
            }
        });
        part(ui, FOLD_WEATHER, &mut |ui| {
            ui.toggle_value(&mut opts.weather, "Weather").on_hover_text(WEATHER);
        });
        // The zoom and the events graph: on the line, else in *More*.
        let cam = &mut self.cam;
        let mut fit = false;
        let mut graph = false;
        let zoom = cam.map_or(1.0, |c| c.1);
        let zoom_parts = |ui: &mut egui::Ui, cam: &mut Option<(Vec2, f32)>, fit: &mut bool| {
            if ui.button("-").on_hover_text("Zoom out").clicked() {
                *cam = cam.map(|(c, z)| (c, (z / 1.25).max(0.02)));
            }
            ui.label(format!("{:.0}%", zoom * 100.0));
            if ui.button("+").on_hover_text("Zoom in").clicked() {
                *cam = cam.map(|(c, z)| (c, (z * 1.25).min(16.0)));
            }
            if ui.button("Fit").on_hover_text("The whole map (Home)").clicked() {
                *fit = true;
            }
        };
        const GRAPH: &str = "The map's events as a graph: who has events, what they run, raise and set, where they lead";
        // (A structure's own map has no events of its own.)
        let has_graph = !name.starts_with('@');
        part(ui, FOLD_ZOOM, &mut |ui| {
            ui.separator();
            zoom_parts(ui, cam, &mut fit);
        });
        if has_graph {
            part(ui, FOLD_GRAPH, &mut |ui| {
                ui.separator();
                if ui.button("Events graph").on_hover_text(GRAPH).clicked() {
                    graph = true;
                }
            });
        }
        if folded(FOLD_GRAPH) && (has_graph || folded(FOLD_ZOOM)) {
            ui.separator();
            menu_caret(ui, "More", false, "What doesn't fit on the bar: the zoom, the events graph", |ui| {
                if folded(FOLD_ZOOM) {
                    ui.horizontal(|ui| zoom_parts(ui, cam, &mut fit));
                }
                if has_graph && ui.button("Events graph").on_hover_text(GRAPH).clicked() {
                    graph = true;
                }
            });
        }
        self.bar.widths = widths;
        if fit {
            self.fit(p.ws, name);
        }
        if graph {
            p.asks.push(Ask::Graph);
        }
        if doc_of(p.ws, name).is_some_and(|d| d.is_dirty()) {
            ui.weak("changed");
        }
        // (The first side undone, deleted or renamed: nothing waits any more.)
        if p.link.as_ref().is_some_and(|(map, zone)| !p.ws.transition_waits(map, zone)) {
            *p.link = None;
        }
        if let Some((map, zone)) = p.link.clone() {
            // (Another map shown while a transition waits: its Zones tool is ready to draw the other side, once.)
            let ready = (map.clone(), zone.clone());
            if map != name && !name.starts_with('@') && self.link_ready.as_ref() != Some(&ready) {
                self.link_ready = Some(ready);
                self.tool = Tool::Zones;
                self.zone_kind = "Transition".into();
            }
            ui.separator();
            ui.colored_label(ui.visuals().warn_fg_color, format!("{map}: {zone} waits for its other side")).on_hover_text("Open another map: its Zones tool is ready to drag a Transition zone there, and the two become each other's other side.");
            if ui.small_button("Stop").clicked() {
                *p.link = None;
            }
        }
    }

    fn fit(&mut self, ws: &Workspace, name: &str) {
        let Some(doc) = doc_of(ws, name) else { return };
        let ts = ws.ts();
        let (w, h) = (doc.map.width as f32 * ts, doc.map.height as f32 * ts);
        let look = self.look();
        self.cam = Some((vec2(w / 2.0, h / 2.0), Look::fit(w, h, look.screen).clamp(0.02, 16.0)));
    }

    // ------------------------------------------------------------ the tool's panel

    fn tool_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.tool.label()).strong());
        ui.weak(self.tool.help());
        ui.separator();
        match self.tool {
            Tool::Select | Tool::Collision => {}
            Tool::Terrain => self.terrain_panel(ui, p),
            Tool::Place => self.place_panel(ui, p),
            Tool::Build => self.build.panel(ui, p),
            Tool::Zones => {
                let Some(Shape::Choice(variants)) = schema::zone().at("/kind").map(|n| n.shape()) else { return };
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.zone_round, false, "Rectangle").on_hover_text("The new zone is the rectangle dragged");
                    ui.selectable_value(&mut self.zone_round, true, "Round").on_hover_text("The new zone is the circle or ellipse that fits in the rectangle dragged (a round clearing's encounter, a pond's fishing spot); its Shape in the Inspector changes it later");
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for v in &variants {
                        let r = ui.selectable_label(self.zone_kind == v.name, schema::variant_label(v.name));
                        let help = v.help();
                        let r = if help.is_empty() { r } else { r.on_hover_text(help) };
                        if r.clicked() {
                            self.zone_kind = v.name.to_string();
                        }
                    }
                });
            }
        }
    }

    fn terrain_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        let ts = p.ws.ts();
        ui.horizontal_wrapped(|ui| {
            for m in GroundMode::ALL {
                if ui.selectable_label(self.ground_mode == m, m.label()).on_hover_text(m.help()).clicked() {
                    self.ground_mode = m;
                }
            }
        });
        if self.ground_mode == GroundMode::Water {
            self.water_panel(ui, p);
            return;
        }
        if matches!(self.ground_mode, GroundMode::Brush | GroundMode::Line | GroundMode::Smooth) || (self.ground_mode.round() && self.ground_ring) {
            let mut tiles = self.brush.size * 2.0 / ts;
            let r = ui.add(egui::Slider::new(&mut tiles, 0.25..=8.0).step_by(0.25).suffix(" tiles")).on_hover_text("The brush's width; [ and ] change it");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Brush width"));
            if r.changed() {
                self.brush.size = tiles * ts / 2.0;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if self.ground_mode == GroundMode::Brush {
                ui.selectable_value(&mut self.brush.square, false, "Round");
                ui.selectable_value(&mut self.brush.square, true, "Square");
            }
            if self.ground_mode.round() {
                ui.selectable_value(&mut self.ground_ring, false, "Filled").on_hover_text("A lake, a clearing, a plaza");
                ui.selectable_value(&mut self.ground_ring, true, "Ring").on_hover_text("Only a band as wide as the brush along its edge: a path round a pond");
            }
            if !matches!(self.ground_mode, GroundMode::Fill | GroundMode::Smooth) {
                ui.checkbox(&mut self.brush.snap, "On tiles").on_hover_text("Squares, rectangles, line ends, circles and ellipses lie on whole tiles (else on the ground's cells, an eighth of a tile); Ctrl does it for one circle or ellipse");
            }
        });
        ui.separator();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if ui.add(egui::Button::selectable(self.material.as_deref() == Some(""), "Erase (no ground)").truncate()).on_hover_text("Takes the painted ground away (Shift does it with any material)").clicked() {
                pick = Some(String::new());
            }
            let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == RefKind::Material) else { return };
            for (id, label) in list {
                let r = ui
                    .horizontal(|ui| {
                        if let Some(rs) = p.rs {
                            crate::thumbs::boxed(ui, 30.0, || p.thumbs.of(p.ws, rs, RefKind::Material, id));
                        }
                        ui.add(egui::Button::selectable(self.material.as_deref() == Some(id.as_str()), if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(id)
                    })
                    .inner;
                if r.clicked() {
                    pick = Some(id.clone());
                }
                if r.double_clicked() {
                    p.asks.push(Ask::OpenDef(RefKind::Material, id.clone()));
                }
            }
        });
        if let Some(pick) = pick {
            self.material = Some(pick);
        }
    }

    /// The Terrain tool's *Water's way*: how the body of water clicked last runs, and buttons that
    /// set it.
    fn water_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        use rustpg_engine::map::WaterFlow;
        ui.label(GroundMode::Water.help());
        ui.separator();
        let Some(at) = self.water_at else {
            ui.label("Click a body of water on the map.");
            return;
        };
        let Some(way) = p.ws.water_way_at(at) else {
            self.water_at = None;
            return;
        };
        ui.label(water_way_said(way));
        let mut set = None;
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(way == Some(WaterFlow::Still), "Still").on_hover_text("A pond, a lake, a moat: only the wind moves it").clicked() {
                set = Some(Some(WaterFlow::Still));
            }
            if ui.selectable_label(way.is_none(), "Its own way").on_hover_text("Still when it reaches no edge of the map, else it runs toward where it leaves the map").clicked() {
                set = Some(None);
            }
        });
        ui.label("Runs toward");
        ui.horizontal_wrapped(|ui| {
            for k in 0..8 {
                let deg = k as f32 * 45.0;
                let word = editor_core::mapedit::compass_word(deg);
                let on = matches!(way, Some(WaterFlow::Toward(d)) if editor_core::mapedit::compass_word(d) == word);
                let r = ui.selectable_label(on, word).on_hover_text(format!("Downstream toward the {word} of the map ({deg:.0} degrees)"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Runs {word}")));
                if r.clicked() {
                    set = Some(Some(WaterFlow::Toward(deg)));
                }
            }
        });
        if let Some(way) = set {
            let r = p.ws.set_water_way(at, way);
            p.ws.set_status(r.unwrap_or_else(|e| e));
        }
    }

    fn place_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        const KINDS: [(RefKind, &str); 5] = [(RefKind::Character, "Characters"), (RefKind::Prop, "Props"), (RefKind::Item, "Items"), (RefKind::Structure, "Structures"), (RefKind::Scatter, "Scatter sets")];
        ui.add(egui::TextEdit::singleline(&mut self.place_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search what to place"));
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.place_kind.is_none(), "All").clicked() {
                self.place_kind = None;
            }
            for (kind, label) in KINDS {
                let r = ui.selectable_label(self.place_kind == Some(kind), label);
                crate::tourpanel::mark(ui, &format!("place:{}", kind.name()), r.rect);
                if r.clicked() {
                    self.place_kind = Some(kind);
                }
            }
        });
        if let Some((kind, id)) = self.place.clone() {
            ui.horizontal(|ui| {
                ui.weak(format!("Placing {id}"));
                if ui.small_button("Stop").on_hover_text("Esc, or right-click on the map").clicked() {
                    self.place = None;
                }
            });
            match kind {
                RefKind::Prop if !p.ws.prop_acts(&id) => {
                    let def = p.ws.project.db.prop(&id);
                    ui.weak("Scenery: it stands there. Select it and Make interactive to give it a name and events.");
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Layer").on_hover_text("On the ground under everyone, standing among everyone by its feet, or above everyone (treetops, roofs)");
                        ui.selectable_value(&mut self.place_layer, None, "Its own");
                        for l in DecorLayer::ALL {
                            ui.selectable_value(&mut self.place_layer, Some(l), layer_label(l));
                        }
                    });
                    ui.checkbox(&mut self.place_flip, "Mirror at random").on_hover_text("Each one placed is mirrored left to right half of the time");
                    if def.is_some_and(|d| d.turns()) && ui.button(format!("Turned {} degrees · Turn", rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle))).on_hover_text("R: a quarter, or 15 degrees for what turns freely (Shift+R back, Alt+R one degree)").clicked() {
                        self.turn_placing(p.ws, 15);
                    }
                    if def.is_some_and(build::hangs_on_wall) {
                        ui.weak(WALL_HINT);
                    }
                    if def.is_some_and(|d| d.snap > 0 && !build::hangs_on_wall(d)) {
                        ui.weak("Drag for a row of them.");
                    }
                }
                RefKind::Prop => {
                    ui.weak("An object: it does something (events, states, things in it) or is a thing to use (Interactive when placed), so it is placed with a name to give and events of its own.");
                    if p.ws.project.db.prop(&id).is_some_and(build::hangs_on_wall) {
                        ui.weak(WALL_HINT);
                    }
                }
                RefKind::Scatter => {
                    let ts = p.ws.ts();
                    let mut tiles = self.scatter_size * 2.0 / ts;
                    let r = ui.add(egui::Slider::new(&mut tiles, 0.5..=16.0).step_by(0.5).suffix(" tiles")).on_hover_text("The brush's width; [ and ] change it");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Brush width"));
                    if r.changed() {
                        self.scatter_size = tiles * ts / 2.0;
                    }
                }
                _ => {}
            }
            if kind == RefKind::Prop {
                self.along_panel(ui, p.ws, &id);
            }
        }
        ui.separator();
        let f = self.place_filter.trim().to_lowercase();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Nothing to place: the project has none (of the kind picked), or nothing fits.
            let offered = |kind: RefKind| p.lists.iter().find(|(k, _)| *k == kind).map_or(0, |(_, l)| l.len());
            let there: usize = KINDS.iter().filter(|(k, _)| self.place_kind.is_none_or(|x| x == *k)).map(|(k, _)| offered(*k)).sum();
            if there == 0 {
                let what = self.place_kind.map_or("nothing to place".to_string(), |k| format!("no {}", crate::shell::lower(&crate::shell::plural(k.label()))));
                ui.weak(format!("This game has {what} yet."));
                if ui.small_button(format!("New {}…", crate::shell::lower(self.place_kind.unwrap_or(RefKind::Prop).label()))).clicked() {
                    p.asks.push(Ask::New(self.place_kind.unwrap_or(RefKind::Prop)));
                }
                ui.weak("The asset library (in the Project browser, under Game) has ready-made ones.");
            } else if !f.is_empty() && !KINDS.iter().filter(|(k, _)| self.place_kind.is_none_or(|x| x == *k)).any(|(k, _)| p.lists.iter().find(|(x, _)| x == k).is_some_and(|(_, l)| l.iter().any(|(id, label)| id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)))) {
                ui.weak("Nothing fits what is typed.");
            }
            for (kind, title) in KINDS {
                if self.place_kind.is_some_and(|k| k != kind) {
                    continue;
                }
                let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == kind) else { continue };
                let rows: Vec<&(String, String)> = list.iter().filter(|(id, label)| f.is_empty() || id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)).collect();
                if rows.is_empty() {
                    continue;
                }
                if self.place_kind.is_none() {
                    ui.weak(title);
                }
                for (id, label) in rows {
                    let armed = self.place.as_ref().is_some_and(|(k, i)| *k == kind && i == id);
                    let r = ui
                        .horizontal(|ui| {
                            if let (Some(rs), true) = (p.rs, crate::thumbs::has_pictures(kind)) {
                                crate::thumbs::boxed(ui, 30.0, || p.thumbs.of(p.ws, rs, kind, id));
                            }
                            ui.add(egui::Button::selectable(armed, if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(format!("{} · {id}", kind.label()))
                        })
                        .inner;
                    if r.clicked() {
                        pick = Some((kind, id.clone()));
                    }
                    if r.double_clicked() {
                        p.asks.push(Ask::OpenDef(kind, id.clone()));
                    }
                }
            }
        });
        if let Some(pick) = pick {
            self.place = Some(pick);
            self.place_turn = 0;
            self.place_angle = 0;
        }
    }

    /// The Place tool's *Along a line* for prop `id` (0.43): the switch and the spacing.
    fn along_panel(&mut self, ui: &mut egui::Ui, ws: &Workspace, id: &str) {
        ui.checkbox(&mut self.place_along, "Along a line").on_hover_text("Drag from one end to the other, or click corner after corner and double click (or Enter) where the line ends: the prop is placed along the line, each piece turned so its long side follows it (cliff pieces, fences, hedges). A prop that keeps quarter turns (fences, hedges) runs along rows and columns. R turns the pieces further; Backspace takes the last corner back, Esc cancels. Shift: the corners free, else on half tiles");
        if !self.place_along {
            return;
        }
        let own = ws.project.db.prop(id).map_or(1.0, |d| editor_core::along::piece_length(d) / ws.ts());
        ui.horizontal(|ui| {
            let l = ui.label("Spacing");
            ui.add(egui::DragValue::new(&mut self.along_step).range(0.0..=32.0).speed(0.05).max_decimals(2).suffix(" tiles")).labelled_by(l.id).on_hover_text("How far apart the pieces stand at most; 0: each piece's own length (the long side of its hitbox)");
        });
        if self.along_step <= 0.0 {
            ui.weak(format!("0: each piece's own length, {own:.2} tiles"));
        }
    }

    /// The *Along a line* drag's two ends, as they are placed: on half tiles, or free with Shift.
    fn along_end(&self, ws: &Workspace, world: Vec2) -> Vec2 {
        if self.shift {
            world.round()
        } else {
            let h = ws.ts() / 2.0;
            (world / h).round() * h
        }
    }

    /// The *Along a line* spacing in world pixels (`None`: each piece's own length).
    fn along_step_px(&self, ws: &Workspace) -> Option<f32> {
        (self.along_step > 0.0).then(|| self.along_step * ws.ts())
    }

    /// Where the Place tool puts scenery prop `id` down with the pointer at `w` and how it is turned (quarters): as
    /// pressing would (a window onto the wall piece under the pointer, turned to its face).
    fn scenery_ghost_spot(&self, ws: &Workspace, id: &str, w: Vec2) -> (Vec2, u8) {
        match Snap::of_keys(self.shift, self.ctrl) {
            Snap::Own => ws.scenery_place(id, w, self.place_turn),
            snap => (ws.scenery_spot_with(id, w, snap), self.place_turn),
        }
    }

    /// The props the Place tool is about to put down with the pointer where it is (one prop, or the pieces of *Along a
    /// line*), for the scene to draw with the map's own at their real angle ([`crate::scene::Ghost`]).
    fn placing_ghosts<'a>(&self, scene: &Scene, ws: &'a Workspace) -> Vec<crate::scene::Ghost<'a>> {
        let (Some(w), Tool::Place) = (self.hover, self.tool) else { return Vec::new() };
        if matches!(self.drag, Some(Drag::Region { .. } | Drag::NewZone { .. })) {
            return Vec::new();
        }
        let db = &ws.project.db;
        let turned = |def: &rustpg_engine::defs::PropDef, degrees: i32| {
            let (t, a) = rustpg_engine::decor::split_degrees(degrees);
            if def.turns() {
                (rustpg_engine::decor::turn_facing(t), if def.turns_freely() { a as f32 } else { 0.0 })
            } else {
                (rustpg_engine::entity::Facing::Down, 0.0)
            }
        };
        match &self.place {
            Some((RefKind::Prop, id)) if self.place_along => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let from = match &self.drag {
                    Some(Drag::Along { from, .. }) => Some(*from),
                    _ => None,
                };
                let line = self.along_line(ws, id, from, self.along_end(ws, w));
                if !line.windows(2).any(|q| q[0].distance(q[1]) >= 1.0) {
                    return Vec::new();
                }
                let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
                ws.along_pieces(id, &line, self.along_step_px(ws), turn).map_or_else(
                    |_| Vec::new(),
                    |pieces| {
                        pieces
                            .iter()
                            .map(|piece| {
                                let (facing, angle) = turned(def, piece.degrees);
                                (def, facing, angle, piece.feet, 0.0)
                            })
                            .collect()
                    },
                )
            }
            Some((RefKind::Prop, id)) if !ws.prop_acts(id) => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let (at, turn) = self.scenery_ghost_spot(ws, id, w);
                let facing = rustpg_engine::decor::turn_facing(if def.turns() { turn } else { 0 });
                let angle = if def.turns_freely() { self.place_angle as f32 } else { 0.0 };
                // (On a pier or a bridge: standing on its top, as it will be drawn.)
                let on = if def.walk_on.is_some() { 0.0 } else { ws.doc.as_ref().map_or(0.0, |d| scene.decks(&d.map).height_at(rustpg_engine::decks::prop_middle(def, at, facing, false))) };
                vec![(def, facing, angle, at, on)]
            }
            Some((RefKind::Prop, id)) => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let (feet, facing) = ws.entity_place(EntityKind::Prop, id, w, Snap::of_keys(self.shift, self.ctrl), self.place_turn);
                let facing = facing.or_else(|| (def.turns() && self.place_turn > 0).then(|| rustpg_engine::decor::turn_facing(self.place_turn)));
                let angle = if def.turns_freely() { self.place_angle as f32 } else { 0.0 };
                let facing = if angle != 0.0 { facing.or(Some(rustpg_engine::entity::Facing::Down)) } else { facing };
                facing.map(|f| vec![(def, f, angle, feet, 0.0)]).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The prop *Along a line* places, when it is on with the Place tool.
    fn along_prop(&self) -> Option<String> {
        match &self.place {
            Some((RefKind::Prop, id)) if self.place_along && self.tool == Tool::Place => Some(id.clone()),
            _ => None,
        }
    }

    /// The points of the line being made as they will be placed (world pixels): the corners clicked, then `from` (where a
    /// drag went down, when no corner is clicked yet) and the end at `to`; held to rows and columns for a prop that keeps
    /// quarter turns (`along::held`).
    fn along_line(&self, ws: &Workspace, prop: &str, from: Option<Vec2>, to: Vec2) -> Vec<Vec2> {
        let mut points = self.along_corners.clone();
        if points.is_empty() {
            points.extend(from);
        }
        points.push(to);
        ws.along_held(prop, &points)
    }

    /// The button went up on an *Along a line* press at `from` (world, snapped): a drag (`click` false) without corners
    /// places the line from `from` to here at once; a click (or a drag while corners are set) sets the next corner here,
    /// and a double click or a click on the last corner again places the line through them all.
    fn along_released(&mut self, p: &mut Parts, from: Vec2, world: Vec2, click: bool, double: bool) {
        let Some(prop) = self.along_prop() else { return };
        let to = self.along_end(p.ws, world);
        if !click && self.along_corners.is_empty() {
            // (As dragged: `place_along` holds it to a row or a column as the preview showed, and says so.)
            let line = [from, to];
            let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
            match p.ws.place_along(&prop, &line, self.along_step_px(p.ws), turn, None, self.place_layer) {
                Ok((placed, _)) => self.sel = placed,
                Err(e) => p.ws.set_status(e),
            }
            return;
        }
        let Some(&last) = self.along_corners.last() else {
            self.along_corners.push(to);
            p.ws.set_status("First corner: click the next ones; a double click (or Enter) where the line ends places it, Backspace takes the last corner back, Esc cancels");
            return;
        };
        // (The corners are kept as clicked: the line is held to rows and columns where it is drawn and placed, and the
        // sentence then says so.)
        let again = to.distance(last) < 1.0;
        if !again {
            self.along_corners.push(to);
        }
        if double || again {
            self.along_finish(p);
        } else {
            p.ws.set_status(format!("Corner {}: click the next one; a double click (or Enter) places the line, Backspace takes this corner back, Esc cancels", self.along_corners.len()));
        }
    }

    /// The corners clicked are placed as one line, one step of the history (a double click, Enter, `mapalong done`).
    fn along_finish(&mut self, p: &mut Parts) {
        let corners = std::mem::take(&mut self.along_corners);
        let Some(prop) = self.along_prop() else { return };
        if corners.len() < 2 {
            p.ws.set_status("A line needs two corners at least: click where it starts, where it turns, and double click where it ends");
            return;
        }
        let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
        match p.ws.place_along(&prop, &corners, self.along_step_px(p.ws), turn, None, self.place_layer) {
            Ok((placed, _)) => self.sel = placed,
            Err(e) => p.ws.set_status(e),
        }
    }

    /// The script's `mapalong on|off [STEP]`: the Place tool's *Along a line* and its spacing in tiles (0: each piece's own length).
    /// `mapalong done|cancel|back`: the corners clicked placed as a line (as Enter), let go of (Esc), the last one taken back
    /// (Backspace).
    pub fn along_word(&mut self, args: &[String]) -> Result<(), String> {
        match args.first().map(String::as_str) {
            Some("on") => self.place_along = true,
            Some("off") => {
                self.place_along = false;
                self.along_corners.clear();
            }
            Some("done") => {
                self.along_done = true;
                return Ok(());
            }
            Some("cancel") => {
                self.along_corners.clear();
                return Ok(());
            }
            Some("back") => {
                self.along_corners.pop();
                return Ok(());
            }
            _ => return Err("mapalong on|off [STEP] | done | cancel | back".into()),
        }
        if let Some(w) = args.get(1) {
            self.along_step = w.parse::<f32>().map_err(|_| format!("{w} isn't a number of tiles"))?.max(0.0);
        }
        self.tool = Tool::Place;
        Ok(())
    }

    // ------------------------------------------------------------ outliner and inspector

    fn side(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let half = (ui.available_height() * 0.38).max(120.0);
        ui.add_space(4.0);
        let mut clear: Option<bool> = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("On this map").strong());
            // (The menu on the right, the search taking what is left.)
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("...", |ui| {
                    if ui.button("Show all").on_hover_text("Everything hidden on this map is drawn again").clicked() {
                        clear = Some(false);
                        ui.close();
                    }
                    if ui.button("Unlock all").on_hover_text("Everything locked on this map can be clicked again").clicked() {
                        clear = Some(true);
                        ui.close();
                    }
                })
                .response
                .on_hover_text("Show all, Unlock all")
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Outliner menu"));
                ui.add(egui::TextEdit::singleline(&mut self.outliner_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search this map"));
            });
        });
        if let Some(lock) = clear {
            let n = p.ws.clear_view_marks(name, lock);
            p.ws.set_status(match (n, lock) {
                (0, false) => "Nothing on this map is hidden".to_string(),
                (0, true) => "Nothing on this map is locked".to_string(),
                (n, false) => format!("Shown again: {n}"),
                (n, true) => format!("Unlocked: {n}"),
            });
        }
        let f = self.outliner_filter.trim().to_lowercase();
        let mut click: Option<(Selection, bool)> = None;
        let mut pick_scenery: Option<u16> = None;
        let mut empty_tool: Option<Tool> = None;
        // An eye or a lock clicked: these things, the lock or the eye, set or not.
        let mut mark: Option<(Vec<Selection>, bool, bool)> = None;
        if let Some(doc) = doc_of(p.ws, name) {
            let ws = &*p.ws;
            let (hidden, locked) = (ws.view_marks(name, false), ws.view_marks(name, true));
            let marks = |sel: &Selection| (hidden.has(&doc.map, sel), locked.has(&doc.map, sel));
            egui::ScrollArea::vertical().id_salt("outliner").max_height(half).auto_shrink([false, false]).show(ui, |ui| {
                let groups = [("Characters", EntityKind::Character), ("Objects", EntityKind::Prop), ("Items", EntityKind::Item)];
                for (title, kind) in groups {
                    let rows: Vec<(u32, String, &str)> = doc
                        .map
                        .entities
                        .iter()
                        .filter(|e| e.kind == kind)
                        .map(|e| (e.uid, if e.name.is_empty() { ws.def_label(e.kind, &e.def) } else { e.name.clone() }, e.def.as_str()))
                        .filter(|(_, label, def)| f.is_empty() || label.to_lowercase().contains(&f) || def.to_lowercase().contains(&f))
                        .collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let all: Vec<Selection> = rows.iter().map(|r| Selection::Entity(r.0)).collect();
                    outliner_group(ui, title, &format!("{title} ({})", rows.len()), kind == EntityKind::Character, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for (uid, label, def) in rows {
                            let s = Selection::Entity(uid);
                            let r = outliner_row(ui, &label, self.sel.contains(&s), marks(&s), s, mark).on_hover_text(format!("{def} · number {uid}"));
                            if r.clicked() {
                                click = Some((s, ui.input(|i| i.modifiers.command || i.modifiers.shift)));
                            }
                        }
                    });
                }
                // Scenery by what it is (there is too much of it to list each piece).
                let mut scenery: std::collections::BTreeMap<(String, u16), (usize, Decor)> = std::collections::BTreeMap::new();
                for d in &doc.map.decor {
                    if let Some(id) = doc.map.decor_defs.get(d.def as usize) {
                        let label = ws.def_label(EntityKind::Prop, id);
                        if f.is_empty() || label.to_lowercase().contains(&f) || id.to_lowercase().contains(&f) {
                            scenery.entry((label, d.def)).or_insert((0, *d)).0 += 1;
                        }
                    }
                }
                if !scenery.is_empty() {
                    let all: Vec<Selection> = scenery.values().map(|(_, d)| Selection::Scenery(*d)).collect();
                    let title = format!("Scenery ({})", scenery.values().map(|v| v.0).sum::<usize>());
                    outliner_group(ui, "Scenery", &title, false, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for ((label, slot), (n, one)) in &scenery {
                            let chosen = self.sel.iter().any(|s| matches!(s, Selection::Scenery(d) if d.def == *slot));
                            let s = Selection::Scenery(*one);
                            if outliner_row(ui, &format!("{label} x {n}"), chosen, marks(&s), s, mark).on_hover_text("Selects every one of them on this map").clicked() {
                                pick_scenery = Some(*slot);
                            }
                        }
                    });
                }
                // What gives light (lamps, fires, a character with a torch): the same things as
                // above, found again here; hidden, they give no light in the view.
                let db = &ws.project.db;
                let lit: Vec<(Selection, String, String)> = doc
                    .map
                    .entities
                    .iter()
                    .filter(|e| gives_light(db, e))
                    .map(|e| (Selection::Entity(e.uid), if e.name.is_empty() { ws.def_label(e.kind, &e.def) } else { e.name.clone() }, e.def.clone()))
                    .chain(
                        scenery_lights(db, &doc.map)
                            .into_iter()
                            .map(|(one, n)| (Selection::Scenery(one), format!("{} x {n}", doc.map.decor_defs.get(one.def as usize).map_or_else(String::new, |id| ws.def_label(EntityKind::Prop, id))), doc.map.decor_defs.get(one.def as usize).cloned().unwrap_or_default())),
                    )
                    .filter(|(_, label, def)| f.is_empty() || label.to_lowercase().contains(&f) || def.to_lowercase().contains(&f))
                    .collect();
                if !lit.is_empty() {
                    let all: Vec<Selection> = lit.iter().map(|l| l.0).collect();
                    outliner_group(ui, "Lights", &format!("Lights ({})", lit.len()), false, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for (s, label, def) in &lit {
                            let chosen = match s {
                                Selection::Scenery(one) => self.sel.iter().any(|x| matches!(x, Selection::Scenery(d) if d.def == one.def)),
                                _ => self.sel.contains(s),
                            };
                            let r = outliner_row(ui, label, chosen, marks(s), *s, mark).on_hover_text(format!("{def}: gives light (hidden, it gives none in this view)"));
                            if r.clicked() {
                                match s {
                                    Selection::Scenery(one) => pick_scenery = Some(one.def),
                                    _ => click = Some((*s, ui.input(|i| i.modifiers.command || i.modifiers.shift))),
                                }
                            }
                        }
                    });
                }
                let zones: Vec<&rustpg_engine::map::Zone> = doc.map.zones.iter().filter(|z| f.is_empty() || z.name.to_lowercase().contains(&f)).collect();
                // Nothing here yet: what the list is for, and the tools that fill it.
                if doc.map.entities.is_empty() && doc.map.decor.is_empty() && doc.map.zones.is_empty() {
                    ui.weak("Nothing stands on this map yet. Characters, objects, items and zones are listed here once they are there.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Place something").on_hover_text("The Place tool: pick a character, a prop or an item, then click the map").clicked() {
                            empty_tool = Some(Tool::Place);
                        }
                        if ui.small_button("Paint its ground").on_hover_text("The Terrain tool: pick a material, then drag over the map").clicked() {
                            empty_tool = Some(Tool::Terrain);
                        }
                    });
                } else if !f.is_empty() && scenery.is_empty() && zones.is_empty() && !doc.map.entities.iter().any(|e| e.name.to_lowercase().contains(&f) || e.def.to_lowercase().contains(&f)) {
                    ui.weak("Nothing on this map fits what is typed.");
                }
                if !zones.is_empty() {
                    let all: Vec<Selection> = zones.iter().map(|z| Selection::Zone(z.uid)).collect();
                    outliner_group(ui, "Zones", &format!("Zones ({})", zones.len()), true, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for z in zones {
                            let s = Selection::Zone(z.uid);
                            let kind = schema::variant_label(&variant_name(&serde_json::to_value(&z.kind).unwrap_or_default()));
                            let r = outliner_row(ui, &z.name, self.sel.contains(&s), marks(&s), s, mark).on_hover_text(format!("{kind} · {} x {} tiles at {}, {}", z.w, z.h, z.x, z.y));
                            if r.clicked() {
                                click = Some((s, ui.input(|i| i.modifiers.command || i.modifiers.shift)));
                            }
                        }
                    });
                }
            });
        }
        if let Some((what, lock, on)) = mark {
            p.ws.set_view_marks(name, &what, lock, on);
        }
        if let Some(t) = empty_tool {
            self.tool = t;
        }
        if let Some((s, add)) = click {
            if add {
                match self.sel.iter().position(|x| *x == s) {
                    Some(k) => drop(self.sel.remove(k)),
                    None => self.sel.push(s),
                }
            } else {
                self.select(s);
            }
        }
        if let (Some(slot), Some(doc)) = (pick_scenery, doc_of(p.ws, name)) {
            self.sel = doc.map.decor.iter().filter(|d| d.def == slot).map(|d| Selection::Scenery(*d)).collect();
        }
        ui.separator();
        // (Up and down only: its rows shrink and wrap to the panel's width (narrow forms), so it
        // never scrolls sideways; a bar there was a sign of a row that didn't.)
        // (A tour points at the Inspector of a thing that is selected, when the control it
        // means is scrolled out of view.)
        if matches!(self.sel.as_slice(), [Selection::Entity(_)]) {
            crate::tourpanel::mark(ui, "inspector:thing", ui.available_rect_before_wrap());
        }
        egui::ScrollArea::vertical().id_salt("inspector").auto_shrink([false, false]).show(ui, |ui| {
            crate::form::set_narrow(ui.ctx(), true);
            self.inspector(ui, p, name);
            crate::form::set_narrow(ui.ctx(), false);
            ui.add_space(18.0);
        });
    }

    /// A structure's map with nothing selected: what the structure is called, where it is
    /// filed, how large it is.
    fn structure_facts(&mut self, ui: &mut egui::Ui, p: &mut Parts, id: &str) {
        let Some(def) = p.ws.project.db.structure(id) else { return };
        let (mut name, mut category, mut w, mut h) = (def.name.clone(), def.category.clone(), def.w, def.h);
        let was = (name.clone(), category.clone());
        ui.label(egui::RichText::new(if name.is_empty() { id } else { name.as_str() }).strong());
        ui.weak(format!("A structure · {w} x {h} tiles · {} · {}", things(def.entities.len()), editor_core::words::count_of(def.decor.len(), "piece of scenery")));
        ui.add_space(6.0);
        ui.weak("This is the structure itself: everything here is placed again as one piece by the Place tool. Paint its ground, put things on it, build on it with the tools above; select something to change it here. The darker tiles around it are room for what hangs over its edge: things can stand there, ground and blocked tiles are its own tiles' only.");
        ui.separator();
        egui::Grid::new("structure facts").num_columns(2).show(ui, |ui| {
            let l = ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.0)).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Category").on_hover_text("Where the Place tool files it: Buildings, Rooms, Nature…");
            ui.add(egui::TextEdit::singleline(&mut category).desired_width(200.0)).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Width").on_hover_text("In tiles. Smaller cuts off what stands on the tiles that go; larger adds empty ones to the east.");
            ui.add(egui::DragValue::new(&mut w).range(1..=64).suffix(" tiles")).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Depth").on_hover_text("In tiles, north to south. Larger adds empty ones to the south.");
            ui.add(egui::DragValue::new(&mut h).range(1..=64).suffix(" tiles")).labelled_by(l.id);
            ui.end_row();
        });
        let (dw, dh) = (def.w, def.h);
        if (name.clone(), category.clone()) != was {
            if let Some(mut value) = p.ws.def_value(RefKind::Structure, id) {
                value["name"] = serde_json::Value::String(name);
                value["category"] = serde_json::Value::String(category);
                if let Err(e) = p.ws.set_def_value(RefKind::Structure, id, value) {
                    p.ws.set_status(e);
                }
            }
        }
        if (w, h) != (dw, dh) {
            // (Dragged over many frames, it is one step.)
            crate::shell::hold_step(ui.ctx(), ("resize structure", id));
            if let Err(e) = p.ws.resize_structure(id, w, h) {
                p.ws.set_status(e);
            }
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let Some(doc) = doc_of(p.ws, name) else { return };
        let ts = p.ws.ts();
        match self.sel.as_slice() {
            [] if editor_core::structdoc::structure_of(name).is_some() => {
                let id = editor_core::structdoc::structure_of(name).unwrap_or_default().to_string();
                self.structure_facts(ui, p, &id);
            }
            [Selection::Region((x, y, w, h))] => {
                let (rect, many) = ((*x, *y, *w, *h), doc.map.entities.iter().filter(|e| e.x >= *x as f32 * ts && e.x < (*x + *w) as f32 * ts && e.y >= *y as f32 * ts && e.y < (*y + *h) as f32 * ts).count());
                ui.label(egui::RichText::new(format!("{w} x {h} tiles")).strong());
                ui.weak(format!("From tile {x}, {y}: the painted ground, the scenery, the blocked tiles and {many} character(s), object(s) and item(s) standing there (zones aren't part of it)."));
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy").on_hover_text("With its ground (Ctrl+C); Ctrl+V puts it down under the pointer, on this map or another, as one step").clicked() {
                        act = Some("copy");
                    }
                    if ui.button("Cut").on_hover_text("Copied, then emptied (Ctrl+X)").clicked() {
                        act = Some("cut");
                    }
                    if ui.button("Empty it").on_hover_text("Its ground, scenery, blocked tiles and things go (Delete); zones stay").clicked() {
                        act = Some("delete");
                    }
                });
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Save as structure").strong());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.structure_name).hint_text("its name").desired_width(150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The structure's name"));
                    ui.checkbox(&mut self.structure_ground, "With the ground").on_hover_text("Off for things that sit on any ground (a market stall, a camp)");
                });
                if ui.add_enabled(!self.structure_name.trim().is_empty(), egui::Button::new("Save as structure")).clicked() {
                    match p.ws.save_as_structure(rect, &self.structure_name, self.structure_ground) {
                        Ok(id) => {
                            p.ws.set_status(format!("Saved as the structure {id}"));
                            self.structure_name.clear();
                            p.asks.push(Ask::OpenDef(RefKind::Structure, id));
                        }
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            [] => {
                let m = &doc.map;
                ui.label(egui::RichText::new(name).strong());
                ui.weak(format!("{} x {} tiles · {} · {} · {}", m.width, m.height, things(m.entities.len()), editor_core::words::count_of(m.decor.len(), "piece of scenery"), editor_core::words::count_of(m.zones.len(), "zone")));
                ui.add_space(6.0);
                ui.weak("Select something on the map or in the list above to see and change it here. Below: the map itself.");
                ui.separator();
                // Its size (of the map being worked on).
                if p.ws.doc.as_ref().is_some_and(|d| d.map.name == name) {
                    let (now, id) = ((m.width, m.height), ui.scope_id().with(("map size", name)));
                    let mut size: (u32, u32) = ui.data_mut(|d| d.get_temp(id)).unwrap_or(now);
                    let mut apply = false;
                    ui.horizontal(|ui| {
                        let by = ui.label("Size").on_hover_text("In tiles. The map's top left stays where it is: a smaller map loses the ground and scenery beyond its new right and lower edges.").id;
                        ui.add(egui::DragValue::new(&mut size.0).range(1..=rustpg_engine::map::MAX_MAP_SIZE)).labelled_by(by).on_hover_text("Width in tiles");
                        ui.label("x");
                        ui.add(egui::DragValue::new(&mut size.1).range(1..=rustpg_engine::map::MAX_MAP_SIZE)).on_hover_text("Height in tiles").widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Height"));
                        apply = ui.add_enabled(size != now, egui::Button::new("Resize")).on_hover_text("One step: Ctrl+Z brings the map back as it was").clicked();
                    });
                    if apply {
                        match p.ws.resize_map(size.0, size.1) {
                            Ok(said) => p.ws.set_status(said),
                            Err(e) => p.ws.set_status(format!("Not resized: {e}")),
                        }
                        ui.data_mut(|d| d.remove_temp::<(u32, u32)>(id));
                    } else if size != now {
                        ui.data_mut(|d| d.insert_temp(id, size));
                    } else {
                        ui.data_mut(|d| d.remove_temp::<(u32, u32)>(id));
                    }
                    ui.separator();
                }
                // The map's own settings (the map being worked on: a map beside it shows its facts).
                let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
                let Some(saved) = current.then(|| p.ws.map_settings_value()).flatten() else { return };
                let mut value = self.pending.as_ref().filter(|(s, ..)| *s == Selection::None).map_or_else(|| saved.clone(), |(_, v, _)| v.clone());
                crate::form::library_of(p.ws.lib.lib.as_ref());
                let pass = ui.ctx().cumulative_pass_nr();
                let lib = match (p.rs, p.library.as_deref_mut()) {
                    (Some(rs), Some(library)) => library.form_pictures(&mut *p.ws, rs, pass),
                    _ => None,
                };
                let mut pics = p.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *p.thumbs, ws: &*p.ws, rs, lib });
                let pictures = pics.as_mut().map(|x| x as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: p.lists, maps: &p.ws.maps, show_all: p.show_all, compact: true, pictures, refs: Some(&p.ws.refs), asks: Vec::new(), said: Default::default() };
                crate::sheet::set_tryable(ui.ctx(), true);
                let changed = crate::form::sections_ui(ui, &mut cx, schema::map_settings(), &mut value, schema::MAP_SECTIONS);
                crate::sheet::set_tryable(ui.ctx(), false);
                let tried = crate::sheet::take_tried(ui.ctx());
                let said = cx.said.words().map(str::to_string);
                for ask in cx.asks {
                    match ask {
                        crate::form::Ask::Open(RefKind::Map, map) => p.asks.push(Ask::OpenMap(map)),
                        crate::form::Ask::Open(k, i) => p.asks.push(Ask::OpenDef(k, i)),
                        crate::form::Ask::New(k) => p.asks.push(Ask::New(k)),
                    }
                }
                if let Some((on, k)) = tried.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, Selection::None, on, Some(rustpg_engine::runtime::EventAt::Own(k)));
                }
                if changed {
                    // (Named as the definitions' forms name theirs: *village: Darkness*.)
                    let step = p.ws.object_step_name(Selection::None, said.as_deref());
                    p.ws.begin(&step);
                    self.pending = p.ws.set_map_settings_value(value.clone()).err().map(|e| (Selection::None, value, e));
                }
                if let Some((_, _, why)) = self.pending.as_ref().filter(|(s, ..)| *s == Selection::None) {
                    ui.separator();
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Not taken yet: {why}"));
                    if ui.button("Back to how it was").clicked() {
                        self.pending = None;
                    }
                }
            }
            [Selection::Scenery(d)] => {
                let d = *d;
                let Some(prop) = doc.map.decor_defs.get(d.def as usize).cloned() else { return };
                let def = p.ws.project.db.prop(&prop);
                // (Its states, the first one first: index 0 is the first state; with states by the clock it
                // means "as the clock says".)
                let hours = def.is_some_and(|q| q.has_hours());
                let (turns, states): (bool, Vec<String>) = def.map_or((false, Vec::new()), |q| (q.turns(), q.state_names()));
                ui.horizontal(|ui| {
                    if let Some(rs) = p.rs {
                        crate::thumbs::boxed(ui, 44.0, || p.thumbs.of(p.ws, rs, RefKind::Prop, &prop));
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(p.ws.def_label(EntityKind::Prop, &prop)).heading());
                        ui.weak(format!("Scenery at tile {}, {}", (d.x as f32 / ts).floor(), ((d.y as f32 - 0.5) / ts).floor()));
                    });
                });
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Edit definition").on_hover_text(format!("Opens {prop}: what every one of them is")).clicked() {
                        p.asks.push(Ask::OpenDef(RefKind::Prop, prop.clone()));
                    }
                    if turns && ui.button("Turn").on_hover_text("A quarter further, or 15 degrees for what turns freely (R; Shift+R back)").clicked() {
                        act = Some("turn");
                    }
                    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").on_hover_text("Del").clicked() {
                        act = Some("delete");
                    }
                });
                if let Some(id) = self.replace_menu(ui, p, RefKind::Prop) {
                    p.ws.open_map(name);
                    match p.ws.replace_objects(&[Selection::Scenery(d)], RefKind::Prop, &id) {
                        Ok(now) => self.sel = now,
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                ui.add_space(4.0);
                ui.weak("Scenery only stands there: no name, no events.");
                if ui.button("Make interactive").on_hover_text("Turns it into an object of the map: with a name to give, events, states, things in it. The same prop on the same spot.").clicked() {
                    act = Some("interactive");
                }
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                ui.separator();
                let mut new = d;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Layer").on_hover_text("On the ground under everyone, standing among everyone by its feet, or above everyone (treetops, roofs)");
                    for l in DecorLayer::ALL {
                        ui.selectable_value(&mut new.layer, l, layer_label(l));
                    }
                });
                ui.checkbox(&mut new.flip, "Mirrored").on_hover_text("Left to right");
                if self.place_rows(ui, p, name, Selection::Scenery(d)) {
                    return;
                }
                if states.len() > 1 {
                    let mut k = d.state_index().min(states.len() - 1);
                    let shown = |i: usize| if i == 0 && hours { format!("{} (by the clock)", states[0]) } else { states[i].clone() };
                    egui::ComboBox::from_label("Shown in state").selected_text(shown(k)).show_index(ui, &mut k, states.len(), shown).on_hover_text(if hours {
                        "Its first state lets the clock decide (the states' hours); another state is shown at every hour"
                    } else {
                        "The state this piece of scenery shows"
                    });
                    let turn = d.turn();
                    new.state = k as u8;
                    new.set_turn(turn);
                }
                if new != d {
                    p.ws.open_map(name);
                    if p.ws.set_scenery(d, new) {
                        self.sel = vec![Selection::Scenery(new)];
                    }
                }
            }
            [one] => {
                let one = *one;
                let (title, sub, def, value) = match one {
                    Selection::Entity(uid) => {
                        let Some(e) = doc.map.entity(uid) else { return };
                        let rk = kind_ref(e.kind);
                        let title = if e.name.is_empty() { p.ws.def_label(e.kind, &e.def) } else { e.name.clone() };
                        let tile = ((e.x / ts).floor() as i32, ((e.y - 0.5) / ts).floor() as i32);
                        (title, format!("{} at tile {}, {}", rk.label(), tile.0, tile.1), Some((rk, e.def.clone())), p.ws.entity_value(uid))
                    }
                    Selection::Zone(uid) => {
                        let Some(z) = doc.map.zones.iter().find(|z| z.uid == uid) else { return };
                        (z.name.clone(), "Zone".to_string(), None, p.ws.zone_value(uid))
                    }
                    _ => return,
                };
                let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
                // (Data of a map shown beside the one being worked on is read from it directly.)
                let value = if current { value } else { self.value_of(doc, one) };
                let Some(saved) = value else { return };
                ui.horizontal(|ui| {
                    if let (Some((rk, id)), Some(rs)) = (&def, p.rs) {
                        crate::thumbs::boxed(ui, 44.0, || p.thumbs.of(p.ws, rs, *rk, id));
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&title).heading());
                        ui.weak(sub);
                    });
                });
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if let Some((rk, id)) = &def {
                        if ui.button("Edit definition").on_hover_text(format!("Opens {id}: what every one of them is. What is set here is only this one's.")).clicked() {
                            p.asks.push(Ask::OpenDef(*rk, id.clone()));
                        }
                        if ui.button("Turn").on_hover_text("A quarter further, or 15 degrees for what turns freely (R; Shift+R back)").clicked() {
                            act = Some("turn");
                        }
                        if let (RefKind::Character, Selection::Entity(uid)) = (*rk, one) {
                            let on = self.route_edit == Some(uid);
                            if ui.add(egui::Button::selectable(on, "Add waypoints")).on_hover_text("Click the map: each click adds a waypoint to its patrol route; the right button takes the last one away. Waypoints and the stops of its day are dragged at any time. Esc ends.").clicked() {
                                self.route_edit = (!on).then_some(uid);
                                self.stops_edit = None;
                                self.tool = Tool::Select;
                            }
                        }
                        if let (RefKind::Prop, Selection::Entity(uid)) = (*rk, one) {
                            let why = p.ws.keeps_from_scenery(uid);
                            let r = ui.add_enabled(why.is_none(), egui::Button::new("Make scenery"));
                            let r = r.on_hover_text("Turns it into scenery: it only stands there, without a name or events").on_disabled_hover_text(format!("It can't be scenery: {}", why.unwrap_or_default()));
                            if r.clicked() {
                                act = Some("scenery");
                            }
                        }
                    }
                    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").on_hover_text("Del").clicked() {
                        act = Some("delete");
                    }
                    let transition = saved.pointer("/kind/Transition/target_map").is_some();
                    if transition && ui.button("Link…").on_hover_text("Draw a Transition zone on another map after this: the two become each other's other side").clicked() {
                        *p.link = Some((name.to_string(), title.clone()));
                        self.tool = Tool::Zones;
                        self.zone_kind = "Transition".into();
                    }
                });
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                if let Some((rk, _)) = &def {
                    if let Some(id) = self.replace_menu(ui, p, *rk) {
                        p.ws.open_map(name);
                        if let Err(e) = p.ws.replace_objects(&[one], *rk, &id) {
                            p.ws.set_status(e);
                        }
                        return;
                    }
                }
                ui.separator();
                if let (Selection::Zone(uid), Some(block)) = (one, p.encounter.as_deref_mut()) {
                    if saved.pointer("/kind/Encounter").is_some() {
                        if block.show(ui, p.ws, name, uid) {
                            return;
                        }
                        ui.separator();
                    }
                }
                if matches!(one, Selection::Entity(_)) && self.place_rows(ui, p, name, one) {
                    return;
                }
                // The form shows what was typed last, also while that can't be taken yet.
                let mut value = self.pending.as_ref().filter(|(s, ..)| *s == one).map_or_else(|| saved.clone(), |(_, v, _)| v.clone());
                // A placed prop's state among those its definition has.
                let states: Vec<String> = match &def {
                    Some((RefKind::Prop, id)) => p.ws.project.db.prop(id).map_or(Vec::new(), |q| q.states.iter().map(|s| s.name.clone()).collect()),
                    _ => Vec::new(),
                };
                let mut state_changed = false;
                if !states.is_empty() {
                    let now = value.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let mut pick = now.clone();
                    ui.horizontal(|ui| {
                        let label = ui.label("State").on_hover_text("The state it is in when the map is entered for the first time: one of its definition's states (a chest open, a fire lit)");
                        let combo = egui::ComboBox::from_id_salt("placed state").selected_text(if now.is_empty() { "Its first state" } else { now.as_str() }).show_ui(ui, |ui| {
                            ui.selectable_value(&mut pick, String::new(), "Its first state");
                            for st in &states {
                                ui.selectable_value(&mut pick, st.clone(), st.as_str());
                            }
                        });
                        combo.response.labelled_by(label.id);
                    });
                    if pick != now {
                        value["state"] = pick.into();
                        state_changed = true;
                    }
                }
                let (node, sections) = match one {
                    Selection::Entity(_) => {
                        // (A prop whose definition reads what each one says: a sign. Its text first.)
                        let kind = saved.get("kind").and_then(|k| k.as_str()).unwrap_or("");
                        let says = kind == "Prop" && saved.get("def").and_then(|d| d.as_str()).is_some_and(|d| p.ws.says_own_text(d));
                        (schema::entity(), schema::entity_sections(if says { "Prop that says something" } else { kind }))
                    }
                    _ => (schema::zone(), schema::ZONE_SECTIONS),
                };
                let pass = ui.ctx().cumulative_pass_nr();
                let lib = match (p.rs, p.library.as_deref_mut()) {
                    (Some(rs), Some(library)) => library.form_pictures(&mut *p.ws, rs, pass),
                    _ => None,
                };
                let mut pics = p.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *p.thumbs, ws: &*p.ws, rs, lib });
                let pictures = pics.as_mut().map(|x| x as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: p.lists, maps: &p.ws.maps, show_all: p.show_all, compact: true, pictures, refs: Some(&p.ws.refs), asks: Vec::new(), said: Default::default() };
                // (A structure is no place to play in: its events are tried where it was placed.)
                crate::sheet::set_tryable(ui.ctx(), current && !editor_core::structdoc::is_scratch(name));
                crate::tourpanel::set_scope(ui.ctx(), if matches!(one, Selection::Entity(_)) { "thing:" } else { "" });
                // A character's schedule: its stops added by clicking the map.
                let character = matches!(&def, Some((RefKind::Character, _)));
                // (Its own behaviour, or what its definition does while it has none.)
                let moves = def.as_ref().filter(|_| character).and_then(|(_, id)| p.ws.project.db.character(id)).map(|d| behaviour_words(&d.behavior));
                crate::form::set_field_note(ui.ctx(), moves.map(|w| crate::form::FieldNote { key: "behavior", text: format!("None: as its definition, it {w}") }));
                if let (true, Selection::Entity(uid)) = (character, one) {
                    let help = "Click the map: each click adds a stop to its day, an hour after the last one (08:00 for the first); a click on a bed, a chair or a bench makes it go there. The right button takes the last one away. Esc or this button again ends.";
                    crate::form::set_field_button(ui.ctx(), Some(crate::form::FieldButton { key: "schedule", text: "Add stops on the map", on: self.stops_edit == Some(uid), help }));
                }
                if let (Selection::Entity(_), Some((rk, id))) = (one, &def) {
                    // (What reaches a placed prop: its lock, a bed, a trap… of its definition.)
                    let prop = (*rk == RefKind::Prop).then(|| p.ws.project.db.prop(id).and_then(|d| serde_json::to_value(d).ok())).flatten();
                    crate::sheet::set_place(ui.ctx(), editor_core::events::TriggerPlace::of_value("EntityInstance", &value, prop.as_ref()));
                }
                // Under its own events: its definition's, which play for it too (read here, tried here).
                let inherited = match one {
                    Selection::Entity(uid) => doc_of(p.ws, name).and_then(|d| d.map.entity(uid)).and_then(|e| {
                        let triggers: Vec<serde_json::Value> = p.ws.project.db.def_triggers(e.kind, &e.def).iter().filter_map(|t| serde_json::to_value(t).ok()).collect();
                        (!triggers.is_empty()).then(|| crate::sheet::Inherited { kind: kind_ref(e.kind), id: e.def.clone(), name: p.ws.def_label(e.kind, &e.def), triggers })
                    }),
                    _ => None,
                };
                crate::sheet::set_inherited(ui.ctx(), inherited);
                // (Its pickers offer the asset library's too, as a definition's form does: a Set
                // class action's class, a Learn spell's spell come along when picked.)
                crate::form::library_of(p.ws.lib.lib.as_ref());
                let before = value.clone();
                let changed = crate::form::sections_ui(ui, &mut cx, node, &mut value, sections) || state_changed;
                if let (true, Selection::Entity(_), Some((rk, id))) = (changed, one, &def) {
                    own_from_definition(p.ws, *rk, id, sections, &before, &mut value);
                }
                crate::sheet::set_inherited(ui.ctx(), None);
                let tried_inherited = crate::sheet::take_tried_inherited(ui.ctx());
                crate::form::set_field_button(ui.ctx(), None);
                crate::form::set_field_note(ui.ctx(), None);
                let stops_clicked = crate::form::field_button_clicked(ui.ctx());
                crate::tourpanel::set_scope(ui.ctx(), "");
                crate::sheet::set_tryable(ui.ctx(), false);
                let tried = crate::sheet::take_tried(ui.ctx());
                let said = cx.said.words().map(str::to_string);
                for ask in cx.asks {
                    match ask {
                        crate::form::Ask::Open(RefKind::Map, map) => p.asks.push(Ask::OpenMap(map)),
                        crate::form::Ask::Open(k, i) => p.asks.push(Ask::OpenDef(k, i)),
                        crate::form::Ask::New(k) => p.asks.push(Ask::New(k)),
                    }
                }
                if let Some((on, k)) = tried.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, one, on, Some(rustpg_engine::runtime::EventAt::Own(k)));
                }
                if let Some((on, k)) = tried_inherited.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, one, on, Some(rustpg_engine::runtime::EventAt::Definition(k)));
                }
                if changed {
                    p.ws.open_map(name);
                    // (Named as the definitions' forms name theirs: *elder: Facing*.)
                    let step = p.ws.object_step_name(one, said.as_deref().or(state_changed.then_some("State")));
                    p.ws.begin(&step);
                    let r = match one {
                        Selection::Entity(uid) => p.ws.set_entity_value(uid, value.clone()),
                        Selection::Zone(uid) => p.ws.set_zone_value(uid, value.clone()),
                        _ => Ok(()),
                    };
                    self.pending = r.err().map(|e| (one, value, e));
                }
                if stops_clicked {
                    self.act(p, name, "stops");
                }
                if let Some((_, _, why)) = self.pending.as_ref().filter(|(s, ..)| *s == one) {
                    ui.separator();
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Not taken yet: {why}"));
                    if ui.button("Back to how it was").clicked() {
                        self.pending = None;
                    }
                }
            }
            many => {
                ui.label(egui::RichText::new(format!("{} things selected", many.len())).strong());
                ui.weak("Drag one of them to move them all.");
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Duplicate").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").clicked() {
                        act = Some("delete");
                    }
                    if ui.button("In a row").on_hover_text("All as far from the map's north edge as the first one selected").clicked() {
                        act = Some("row");
                    }
                    if ui.button("In a column").on_hover_text("All as far from the map's west edge as the first one selected").clicked() {
                        act = Some("column");
                    }
                });
                // (Replaced: those of the first one's kind.)
                let kind = many.iter().find_map(|s| match s {
                    Selection::Entity(u) => doc.map.entity(*u).map(|e| kind_ref(e.kind)),
                    Selection::Scenery(_) => Some(RefKind::Prop),
                    _ => None,
                });
                let many = many.to_vec();
                let replaced = kind.and_then(|k| self.replace_menu(ui, p, k).map(|id| (k, id)));
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                if let Some((kind, id)) = replaced {
                    p.ws.open_map(name);
                    match p.ws.replace_objects(&many, kind, &id) {
                        Ok(now) => self.sel = now,
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                let many = many.as_slice();
                // What is selected, with the ground under it, as a structure to place again.
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Save as structure").strong());
                let rect = p.ws.doc.as_ref().filter(|d| d.map.name == name).and_then(|_| p.ws.tiles_of(many));
                let Some(rect) = rect else { return };
                ui.weak(format!("{} x {} tiles with everything standing on them: placed again as one piece (Place, Structures).", rect.2, rect.3));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.structure_name).hint_text("its name").desired_width(150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The structure's name"));
                    ui.checkbox(&mut self.structure_ground, "With the ground").on_hover_text("Off for things that sit on any ground (a market stall, a camp)");
                });
                if ui.add_enabled(!self.structure_name.trim().is_empty(), egui::Button::new("Save as structure")).clicked() {
                    match p.ws.save_as_structure(rect, &self.structure_name, self.structure_ground) {
                        Ok(id) => {
                            p.ws.set_status(format!("Saved as the structure {id}"));
                            self.structure_name.clear();
                            p.asks.push(Ask::OpenDef(RefKind::Structure, id));
                        }
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
        }
    }

    /// *Try it*: asks for the game with the hero beside the thing (in the zone; for the map's
    /// own events where the view looks) and the event raised: event `at` alone, or (`None`) every
    /// event of the thing that waits for `on`, as the game raises it.
    pub fn try_event(&mut self, p: &mut Parts, whose: Selection, on: rustpg_engine::events::TriggerOn, at: Option<rustpg_engine::runtime::EventAt>) {
        use rustpg_engine::runtime::EventAt;
        let ts = p.ws.ts();
        let Some(doc) = p.ws.doc.as_ref() else { return };
        let map = &doc.map;
        let none = |_: RefKind, _: &str| None;
        let when = editor_core::events::trigger_summary(&serde_json::to_value(&on).unwrap_or_default(), &none);
        // (Raised by its name, every event of the owner that waits for it plays, its definition's
        // first. Said, so that what plays is no surprise.)
        let waiting = match whose {
            Selection::Entity(uid) => map.entity(uid).map_or(0, |e| e.triggers.iter().chain(p.ws.project.db.def_triggers(e.kind, &e.def)).filter(|t| t.on == on).count()),
            Selection::Zone(uid) => map.zones.iter().find(|z| z.uid == uid).map_or(0, |z| z.triggers.iter().filter(|t| t.on == on).count()),
            _ => map.triggers.iter().filter(|t| t.on == on).count(),
        };
        let more = match at {
            None if waiting > 1 => format!("; all {waiting} of its events that wait for it play, as in the game"),
            Some(EventAt::Definition(k)) => format!("; its definition's event {}", k + 1),
            _ => String::new(),
        };
        let (tile, what) = match whose {
            Selection::Entity(uid) => {
                let Some(tile) = editor_core::mapedit::beside(map, &p.ws.project.db, uid, ts) else { return };
                (tile, format!("when {when} ({})", p.ws.describe_object(whose)))
            }
            Selection::Zone(uid) => {
                let Some(z) = map.zones.iter().find(|z| z.uid == uid) else { return };
                (((z.x + z.w / 2) as i32, (z.y + z.h / 2) as i32), format!("when {when} (zone {})", z.name))
            }
            _ => {
                let c = self.center();
                (((c.x / ts).floor() as i32, (c.y / ts).floor() as i32), format!("when {when} ({})", map.name))
            }
        };
        p.asks.push(Ask::Try(tile, on, whose, at, format!("{what}{more}")));
    }

    /// *Replace with…*: a searched list of the definitions of `kind`; the one clicked.
    fn replace_menu(&mut self, ui: &mut egui::Ui, p: &mut Parts, kind: RefKind) -> Option<String> {
        let mut pick = None;
        ui.menu_button("Replace with…", |ui| {
            ui.set_min_width(240.0);
            ui.add(egui::TextEdit::singleline(&mut self.replace_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search what to replace with"));
            let f = self.replace_filter.trim().to_lowercase();
            let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == kind) else { return };
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (id, label) in list.iter().filter(|(id, label)| f.is_empty() || id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)) {
                    let r = ui
                        .horizontal(|ui| {
                            if let (Some(rs), true) = (p.rs, crate::thumbs::has_pictures(kind)) {
                                crate::thumbs::boxed(ui, 26.0, || p.thumbs.of(p.ws, rs, kind, id));
                            }
                            ui.add(egui::Button::selectable(false, if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(id)
                        })
                        .inner;
                    if r.clicked() {
                        pick = Some(id.clone());
                        ui.close();
                    }
                }
            });
        })
        .response
        .on_hover_text("Another of its kind in its place: where it stands, with its name and events");
        pick
    }

    fn value_of(&self, doc: &MapDoc, sel: Selection) -> Option<serde_json::Value> {
        match sel {
            Selection::Entity(uid) => doc.map.entity(uid).and_then(|e| serde_json::to_value(e).ok()),
            Selection::Zone(uid) => doc.map.zones.iter().find(|z| z.uid == uid).and_then(|z| serde_json::to_value(z).ok()),
            _ => None,
        }
    }

    /// The Inspector's rows of where a placed thing or a piece of scenery stands and how it is
    /// turned (0.42): its feet in pixels and, for a prop that turns freely, its angle in degrees
    /// (0 = facing south, 90 west). What is typed or dragged is taken when the field lets go, as
    /// one step of the history. True when it changed the map (the caller draws no more this frame).
    fn place_rows(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str, s: Selection) -> bool {
        let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
        let (Some(feet), true) = (p.ws.feet_of(s).filter(|_| current), current) else { return false };
        let free = p.ws.turns_freely(s);
        let deg = p.ws.degrees_of(s).unwrap_or(0);
        let now = [feet.x, feet.y, deg as f32];
        let mut v = match &self.inspect_edit {
            Some((sel, v)) if *sel == s => *v,
            _ => now,
        };
        let mut take = false;
        let mut held = false;
        let ts = p.ws.ts();
        ui.horizontal(|ui| {
            for (k, word) in [(0, "Feet x"), (1, "Feet y")] {
                let l = ui.label(word).on_hover_text("Where its feet (the middle of its hitbox's front edge) are, in world pixels: a tile is 32. Drag it on the map with Ctrl for whole tiles, Ctrl+Shift for half tiles");
                let r = ui.add(egui::DragValue::new(&mut v[k]).speed(1.0).max_decimals(0).range(0.0..=1.0e6)).labelled_by(l.id);
                take |= r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus());
                held |= r.dragged() || r.has_focus();
            }
            ui.weak(format!("tile {}, {}", (v[0] / ts).floor(), ((v[1] - 0.5) / ts).floor()));
        });
        if free {
            ui.horizontal(|ui| {
                let l = ui.label("Angle").on_hover_text("How far it is turned, in degrees: 0 faces south, 90 west, 180 north, 270 east. R turns it 15 degrees further, Alt+R one degree, Shift+R back");
                let r = ui.add(egui::DragValue::new(&mut v[2]).speed(1.0).max_decimals(0).suffix(" degrees")).labelled_by(l.id);
                take |= r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus());
                held |= r.dragged() || r.has_focus();
            });
        }
        if !take {
            self.inspect_edit = held.then_some((s, v));
            return false;
        }
        self.inspect_edit = None;
        let mut sel = s;
        let mut changed = false;
        if v[0].round() != now[0] || v[1].round() != now[1] {
            match p.ws.move_to(sel, vec2(v[0], v[1])) {
                Ok(n) => (sel, changed) = (n, true),
                Err(e) => p.ws.set_status(e),
            }
        }
        if free && v[2].round() as i32 != deg {
            match p.ws.set_degrees(sel, v[2].round() as i32) {
                Ok(n) => (sel, changed) = (n, true),
                Err(e) => p.ws.set_status(e),
            }
        }
        if changed {
            self.sel = vec![sel];
        }
        changed
    }

    /// R while placing (`step`: 15 or 1 degrees, negative with Shift): what turns freely turns
    /// that far, anything else a quarter (back with Shift).
    fn turn_placing(&mut self, ws: &Workspace, step: i32) {
        let free = matches!(&self.place, Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(|d| d.turns_freely()));
        if free {
            let (t, a) = rustpg_engine::decor::split_degrees(rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle) + step);
            (self.place_turn, self.place_angle) = (t, a);
        } else if step < 0 && !matches!(&self.place, Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(build::hangs_on_wall)) {
            self.place_turn = (self.place_turn + 3) % 4;
        } else {
            self.place_turn = next_turn(ws, self.place.as_ref(), self.place_turn);
        }
    }

    /// R on the selection (`step` as [`Self::turn_placing`]): each thing that turns freely turns
    /// `step` degrees, anything else a quarter (back with Shift); each one a step of the history.
    pub fn turn_selection(&mut self, p: &mut Parts, name: &str, step: i32) {
        p.ws.open_map(name);
        for k in 0..self.sel.len() {
            let s = self.sel[k];
            let r = match s {
                _ if p.ws.turns_freely(s) => p.ws.turn_by(s, step).map(|now| self.sel[k] = now),
                Selection::Entity(_) | Selection::Scenery(_) if step < 0 => p.ws.turn_by(s, -90).map(|now| self.sel[k] = now),
                Selection::Entity(uid) => p.ws.turn_entity(uid),
                Selection::Scenery(d) => p.ws.turn_scenery(d).map(|new| self.sel[k] = Selection::Scenery(new)),
                _ => Ok(()),
            };
            if let Err(e) = r {
                p.ws.set_status(e);
            }
        }
    }

    /// Something done with the selection: `delete`, `duplicate`, `turn`, `turnback`, `interactive`,
    /// `scenery`, `copy`, `cut`, `paste`, `row`, `column`, `route`, `hide`, `show`, `lock`,
    /// `unlock`.
    pub fn act(&mut self, p: &mut Parts, name: &str, what: &str) {
        p.ws.open_map(name);
        match what {
            "delete" => {
                let n = p.ws.delete_objects(&self.sel);
                if n > 0 {
                    p.ws.set_status(format!("Deleted {n}"));
                }
                self.sel.clear();
            }
            "duplicate" => {
                let made = p.ws.duplicate_objects(&self.sel);
                if !made.is_empty() {
                    self.sel = made;
                }
            }
            // (As R and Shift+R: a quarter, or 15 degrees for what turns freely.)
            "turn" => self.turn_selection(p, name, 15),
            "turnback" => self.turn_selection(p, name, -15),
            "interactive" => {
                if let [Selection::Scenery(d)] = self.sel.as_slice() {
                    match p.ws.make_interactive(*d) {
                        Ok(uid) => self.sel = vec![Selection::Entity(uid)],
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            "scenery" => {
                if let [Selection::Entity(uid)] = self.sel.as_slice() {
                    match p.ws.make_scenery(*uid) {
                        Ok(d) => self.sel = vec![Selection::Scenery(d)],
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            "copy" | "cut" => match p.ws.copy_objects(&self.sel) {
                Some(clip) => {
                    let (n, clip_size) = (clip.len(), clip.region_size());
                    p.ws.clip = Some(clip);
                    if what == "cut" {
                        p.ws.delete_objects(&self.sel);
                        self.sel.clear();
                    }
                    let done = if what == "cut" { "Cut" } else { "Copied" };
                    p.ws.set_status(match clip_size {
                        Some((w, h)) => format!("{done} a region of {w} x {h} tiles with its ground: Ctrl+V puts it down under the pointer, on this map or another"),
                        None => format!("{done} {n}: Ctrl+V puts {} down under the pointer, on this map or another", if n == 1 { "it" } else { "them" }),
                    });
                }
                None => p.ws.set_status("Select something to copy first"),
            },
            // (Under the pointer; from a menu: where the menu was opened.)
            "paste" | "paste here" => match p.ws.clip.clone() {
                Some(clip) => {
                    let ts = p.ws.ts();
                    let at = self.hover.filter(|_| what == "paste").map_or(if what == "paste" { let c = self.center(); ((c.x / ts).floor() as i32, (c.y / ts).floor() as i32) } else { self.menu_tile }, |w| ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32));
                    let made = p.ws.paste_objects(&clip, at);
                    if made.is_empty() {
                        p.ws.set_status("Nothing of it fits on the map there");
                    } else {
                        p.ws.set_status(match clip.region_size() {
                            Some((w, h)) => format!("Pasted a region of {w} x {h} tiles with its ground"),
                            None => format!("Pasted {}", made.len()),
                        });
                        self.sel = made;
                    }
                }
                None => p.ws.set_status("Nothing was copied yet (Ctrl+C on a selection)"),
            },
            "row" | "column" => self.sel = p.ws.align_objects(&self.sel, what == "row"),
            // (`try K`: event K of the selected thing alone, from 1; with nothing selected the
            // map's own. `try def K`: event K of the selected thing's definition.)
            what if what.starts_with("try") => {
                use rustpg_engine::runtime::EventAt;
                let word = what.trim_start_matches("try").trim();
                let (def, word) = match word.strip_prefix("def") {
                    Some(rest) if rest.is_empty() || rest.starts_with(' ') => (true, rest.trim()),
                    _ => (false, word),
                };
                let k = word.parse::<usize>().unwrap_or(1).max(1) - 1;
                let whose = self.sel.first().copied().unwrap_or(Selection::None);
                // (An event by its name, `try Interact`: every event waiting for it, its
                // definition's too, as the game raises it.)
                let named: Option<rustpg_engine::events::TriggerOn> = serde_json::from_value(serde_json::Value::String(word.to_string())).ok();
                let db = &p.ws.project.db;
                let one = p.ws.doc.as_ref().and_then(|d| match whose {
                    Selection::Entity(uid) if def => d.map.entity(uid).and_then(|e| db.def_triggers(e.kind, &e.def).get(k)).map(|t| t.on.clone()),
                    Selection::Entity(uid) => d.map.entity(uid).and_then(|e| e.triggers.get(k)).map(|t| t.on.clone()),
                    Selection::Zone(uid) => d.map.zones.iter().find(|z| z.uid == uid).and_then(|z| z.triggers.get(k)).map(|t| t.on.clone()),
                    _ => d.map.triggers.get(k).map(|t| t.on.clone()),
                });
                let at = if def { EventAt::Definition(k) } else { EventAt::Own(k) };
                match (named, one) {
                    (Some(on), _) => self.try_event(p, whose, on, None),
                    (None, Some(on)) => self.try_event(p, whose, on, Some(at)),
                    (None, None) if def => p.ws.set_status(format!("Its definition has no event {}", k + 1)),
                    (None, None) => p.ws.set_status(format!("It has no event {}", k + 1)),
                }
            }
            // The Outliner's eye and lock for what is selected (the creator's view only).
            "hide" | "show" | "lock" | "unlock" => {
                let (lock, on) = (matches!(what, "lock" | "unlock"), matches!(what, "hide" | "lock"));
                let n = p.ws.set_view_marks(name, &self.sel, lock, on);
                p.ws.set_status(match what {
                    "hide" => format!("Hidden: {n}"),
                    "show" => format!("Shown again: {n}"),
                    "lock" => format!("Locked: {n}"),
                    _ => format!("Unlocked: {n}"),
                });
            }
            // (The map's clicks add waypoints to the selected character's route, or stop doing so.)
            "route" => {
                self.route_edit = match (self.route_edit, self.sel.as_slice()) {
                    (None, [Selection::Entity(uid)]) => Some(*uid),
                    _ => None,
                };
                self.stops_edit = None;
                self.tool = Tool::Select;
            }
            // (The map's clicks add stops to the selected character's daily schedule, or stop doing so.)
            "stops" => {
                let character = |uid: u32| p.ws.doc.as_ref().and_then(|d| d.map.entity(uid)).is_some_and(|e| e.kind == EntityKind::Character);
                self.stops_edit = match (self.stops_edit, self.sel.as_slice()) {
                    (None, [Selection::Entity(uid)]) if character(*uid) => Some(*uid),
                    _ => None,
                };
                if self.stops_edit.is_some() {
                    p.ws.set_status("Click the map to add stops to the day; a bed, a chair or a bench is a stop there. Esc ends.");
                }
                self.route_edit = None;
                self.tool = Tool::Select;
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ the map itself

    fn canvas(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.interact(rect, egui::Id::unique(("map view", name)), egui::Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("Map {name}")));
        let ppp = ui.ctx().pixels_per_point();
        let size = ((rect.width() * ppp).round().max(16.0) as u32, (rect.height() * ppp).round().max(16.0) as u32);
        (self.size, self.rect, self.ppp) = (size, rect, ppp);
        let ts = p.ws.ts();
        if self.cam.is_none() {
            // The first look: the whole map when it is small, else its middle at a size where
            // things can be told apart.
            self.fit(p.ws, name);
            self.cam = self.cam.map(|(c, z)| (c, z.clamp(0.6, 2.0)));
        }
        if let Some((what, centre)) = self.reveal.take() {
            let at = doc_of(p.ws, name).and_then(|d| match what {
                Selection::Entity(uid) => d.map.entity(uid).map(|e| vec2(e.x, e.y)),
                Selection::Zone(uid) => d.map.zones.iter().find(|z| z.uid == uid).map(|z| z.pixel_rect(ts).center()),
                _ => None,
            });
            if let (Some(at), Some((c, z))) = (at, self.cam) {
                let s = self.look().to_screen(at);
                let inside = s.x > 40.0 && s.y > 40.0 && s.x < size.0 as f32 - 40.0 && s.y < size.1 as f32 - 40.0;
                self.cam = Some(if centre { (at, z.max(0.8)) } else { (if inside { c } else { at }, z) });
            }
        }
        self.input_frame(ui, p, name, &resp);
        self.draw(p.ws, name);
        // egui shows the picture; a new size is a new texture.
        if let (Some(rs), Some(screen)) = (p.rs, &self.screen) {
            let view = screen.texture().view();
            let id = match &mut self.texture {
                Some((t, at)) if *at == size => t.id,
                Some((t, at)) => {
                    rs.renderer.write().update_egui_texture_from_wgpu_texture(&rs.device, view, eframe::wgpu::FilterMode::Linear, t.id);
                    *at = size;
                    t.id
                }
                None => {
                    let t = crate::thumbs::Registered::new(rs, view, eframe::wgpu::FilterMode::Linear);
                    let id = t.id;
                    self.texture = Some((t, size));
                    id
                }
            };
            // (The picture isn't fully opaque everywhere: it is laid on the dark it was made for, not
            // on the theme's background, which would wash it out in the light theme.)
            ui.painter().rect_filled(rect, 0.0, egui::Color32::from_gray(27));
            ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        self.labels(ui, p, name);
        // An asset carried over the map (from the Project browser or the Library tab, of this
        // window or another): green when the map puts it down, red when it doesn't.
        let carried = crate::dragref::hover_payload::<crate::librarypage::FromLibrary>(&resp).map(|d| d.0).or_else(|| crate::dragref::hover_payload::<crate::dragref::Payload>(&resp).map(|d| d.0));
        if let Some(kind) = carried {
            let color = if editor_core::library::placeable(kind) { crate::prefs::ok_color(ui) } else { ui.visuals().error_fg_color };
            ui.painter().rect_stroke(resp.rect.shrink(2.0), 3.0, egui::Stroke::new(3.0, color), egui::StrokeKind::Inside);
        }
        self.context_menu(p, name, &resp);
    }

    fn scene<'a>(&self, ws: &'a Workspace) -> Scene<'a> {
        Scene { db: &ws.project.db, assets: &ws.assets, look: self.look(), hour: self.opts.lighting.then_some(self.opts.hour), softness: ws.project.config.shadow_softness, whole_walls: self.opts.whole_walls, outlined: Default::default() }
    }

    /// What the view outlines ([`crate::scene::Outlined`]): the selected things and scenery in
    /// [`SELECTED`], and with the Select tool what a click would select in [`HOVERED`].
    fn outlined(&self, ws: &Workspace, map: &Map, look: crate::scene::Look) -> crate::scene::Outlined {
        let mut out = crate::scene::Outlined::default();
        for s in &self.sel {
            match s {
                Selection::Entity(u) => out.things.push((*u, SELECTED)),
                Selection::Scenery(d) => out.scenery.push((*d, SELECTED)),
                _ => {}
            }
        }
        if let (Some(w), None, Tool::Select) = (self.hover, &self.drag, self.tool) {
            match self.things_at(ws, map, look.to_screen(w)).first() {
                Some(Selection::Entity(u)) if !self.sel.contains(&Selection::Entity(*u)) => out.things.push((*u, HOVERED)),
                Some(Selection::Scenery(d)) if !self.sel.contains(&Selection::Scenery(*d)) => out.scenery.push((*d, HOVERED)),
                _ => {}
            }
        }
        out
    }

    /// What is under pixel `at` of what the Select tool picks: characters, objects and items in
    /// front first, then scenery, then (where zone areas are shown) the zones around it, the
    /// smallest first.
    fn things_at(&self, ws: &Workspace, map: &Map, at: Vec2) -> Vec<Selection> {
        let scene = self.scene(ws);
        let mut out: Vec<Selection> = Vec::new();
        if self.picks.things && self.layers[2] {
            out.extend(scene.entities_at(map, at).into_iter().map(Selection::Entity));
        }
        if self.picks.scenery && self.layers[1] {
            out.extend(scene.scenery_at(map, at).into_iter().map(Selection::Scenery));
        }
        if self.opts.zones && self.picks.zones {
            out.extend(self.zones_at(ws, map, at));
        }
        // What is hidden or locked in the Outliner isn't hit: a click goes on to what is beneath.
        let (hidden, locked) = (ws.view_marks(&map.name, false), ws.view_marks(&map.name, true));
        out.retain(|s| !hidden.has(map, s) && !locked.has(map, s));
        out
    }

    fn zones_at(&self, ws: &Workspace, map: &Map, at: Vec2) -> Vec<Selection> {
        let p = self.look().to_world(at);
        let (hidden, locked) = (ws.view_marks(&map.name, false), ws.view_marks(&map.name, true));
        let mut zones: Vec<_> = map.zones.iter().filter(|z| z.contains(p, ws.ts()) && !hidden.zones.contains(&z.uid) && !locked.zones.contains(&z.uid)).collect();
        zones.sort_by_key(|z| z.w * z.h);
        zones.iter().map(|z| Selection::Zone(z.uid)).collect()
    }

    /// The corners of the selected zone as handles: (pixel, the opposite corner in tile lines).
    fn handles(&self, ws: &Workspace, map: &Map) -> Vec<(u32, Vec2, (i32, i32))> {
        let [Selection::Zone(uid)] = self.sel.as_slice() else { return Vec::new() };
        if !matches!(self.tool, Tool::Select | Tool::Zones) {
            return Vec::new();
        }
        let Some(z) = map.zones.iter().find(|z| z.uid == *uid) else { return Vec::new() };
        let (ts, look) = (ws.ts(), self.look());
        let (x0, y0, x1, y1) = (z.x as i32, z.y as i32, (z.x + z.w) as i32, (z.y + z.h) as i32);
        [(x0, y0, x1, y1), (x1, y0, x0, y1), (x0, y1, x1, y0), (x1, y1, x0, y0)].into_iter().map(|(x, y, fx, fy)| (*uid, look.to_screen(vec2(x as f32 * ts, y as f32 * ts)), (fx, fy))).collect()
    }

    fn input_frame(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str, resp: &egui::Response) {
        let (rect, ppp, ts) = (self.rect, self.ppp, p.ws.ts());
        let over = resp.contains_pointer();
        let i = ui.input(|i| {
            let ptr = &i.pointer;
            (ptr.latest_pos(), ptr.primary_pressed(), ptr.primary_down(), ptr.primary_released(), ptr.secondary_pressed(), ptr.secondary_down(), ptr.button_pressed(egui::PointerButton::Middle), ptr.button_down(egui::PointerButton::Middle), i.modifiers, i.smooth_scroll_delta.y, i.key_down(egui::Key::Space), ptr.delta())
        });
        let (pos, pressed, down, released, rpressed, rdown, mpressed, mdown, mods, scroll, space, delta) = i;
        // (A drag of another window over this one, or a drop let go there: where its pointer is.)
        let pos = crate::dragref::elsewhere(ui.ctx()).or(pos);
        let at = pos.map(|q| vec2((q.x - rect.min.x) * ppp, (q.y - rect.min.y) * ppp));
        let look = self.look();
        // (Selecting and placing on a pier or a bridge: the point of its top under the pointer;
        // painting and zones: the ground's.)
        let decks = match self.tool {
            Tool::Select | Tool::Place => p.ws.doc.as_ref().filter(|d| d.map.name == name).map(|d| rustpg_engine::decks::Decks::of_placed(&d.map, &p.ws.project.db)),
            _ => None,
        };
        let world = at.map(|a| look.to_world(a)).map(|g| decks.as_ref().map_or(g, |d| d.seen_at(g)));
        self.hover = world.filter(|_| over || self.drag.is_some());
        let tile_of = |w: Vec2| ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
        if (pressed || rpressed || mpressed) && over {
            resp.request_focus();
            // The map pressed on is the one being worked on.
            p.ws.open_map(name);
        }
        let focused = resp.has_focus();
        if focused {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            self.keys(ui, p, name);
        }
        // *Along a line* by clicks: placed when asked (Enter, `mapalong done`); let go of when the tool or the prop is.
        if std::mem::take(&mut self.along_done) {
            self.along_finish(p);
        }
        if self.along_prop().is_none() {
            self.along_corners.clear();
        }

        // The wheel zooms around the pointer.
        if let (true, Some(w), Some((c, z))) = (over && scroll != 0.0, world, self.cam) {
            let new = (z * 1.15f32.powf((scroll / 50.0).clamp(-3.0, 3.0))).clamp(0.02, 16.0);
            self.cam = Some((w + (c - w) * (z / new), new));
        }
        // The middle button, or Space with the left one, moves the view.
        if over && (mpressed || (pressed && space)) {
            self.drag = Some(Drag::Pan);
        }
        if matches!(self.drag, Some(Drag::Pan)) {
            if !(mdown || down) {
                self.drag = None;
            } else if let Some((c, z)) = self.cam {
                self.cam = Some((c - look.pan(vec2(delta.x, delta.y) * ppp), z));
            }
            return;
        }
        let (Some(at), Some(world)) = (at, world) else { return };
        let tile = tile_of(world);
        let add = mods.shift || mods.command;
        // A definition dragged out of the Project browser is put down where it is let go; an
        // asset of the Library tab comes into the project first (with what it needs), the same step.
        // (Only what a map takes: anything else let go here, a folder or an event's row, is left alone.)
        let from_library = crate::dragref::released::<crate::librarypage::FromLibrary>(resp, |_| true).map(|d| (d.0, d.1.clone()));
        let from_project = || crate::dragref::released::<crate::dragref::Payload>(resp, |_| true).map(|d| (d.0, d.1.clone()));
        if let Some(dropped) = from_library.clone().or_else(from_project) {
            p.ws.open_map(name);
            if from_library.is_some() {
                if !editor_core::library::placeable(dropped.0) {
                    p.ws.set_status(format!("A {} isn't put on a map: drag it onto the Project browser to bring it in", dropped.0.label().to_lowercase()));
                    return;
                }
                if let Err(e) = p.ws.bring_from_library(dropped.0, &dropped.1, &format!("Place {} from the library", dropped.1)) {
                    p.ws.set_status(e);
                    return;
                }
            }
            let (kind, id) = (dropped.0, dropped.1.as_str());
            let r = match kind {
                RefKind::Structure => p.ws.place_structure(id, tile).map(|made| self.sel = made.into_iter().map(Selection::Entity).collect()),
                RefKind::Prop if !p.ws.prop_acts(id) => p.ws.place_scenery(id, world, None, false, 0).map(|d| self.sel = vec![Selection::Scenery(d)]),
                _ => match entity_kind(kind) {
                    Some(ek) => {
                        p.ws.place_entity_at(ek, id, world, mods.shift, 0).map(|uid| self.sel = vec![Selection::Entity(uid)])
                    }
                    None => Err(format!("a {} isn't placed on a map", kind.name())),
                },
            };
            if let Err(e) = r {
                p.ws.set_status(e);
            }
            return;
        }

        self.shift = mods.shift;
        self.ctrl = mods.command;
        if pressed && over {
            self.cycle = None;
            let Some(doc) = p.ws.doc.as_ref() else { return };
            // A corner of the selected zone.
            if let Some((uid, _, fixed)) = self.handles(p.ws, &doc.map).into_iter().find(|(_, h, _)| h.distance(at) <= 7.0 * ppp) {
                self.drag = p.ws.snap_map().map(|before| Drag::Resize { uid, fixed, before });
                return;
            }
            // A point of the selected character's day; while waypoints are added, a new one.
            if let ([Selection::Entity(uid)], Tool::Select) = (self.sel.as_slice(), self.tool) {
                let uid = *uid;
                let mid = |t: (i32, i32)| look.to_screen(vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts));
                if let Some((spot, _)) = p.ws.spots_of(uid).into_iter().find(|(_, t)| mid(*t).distance(at) <= 8.0 * ppp) {
                    self.drag = p.ws.snap_map().map(|before| Drag::Spot { uid, spot, before });
                    return;
                }
                if self.route_edit == Some(uid) {
                    match p.ws.add_waypoint(uid, tile) {
                        Ok(n) => p.ws.set_status(format!("Waypoint {n}: click on for more, Esc ends")),
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                if self.stops_edit == Some(uid) {
                    // (A bed, a chair or a bench under the pointer: the stop goes to it.)
                    let seat = self.things_at(p.ws, &doc.map, at).into_iter().find_map(|s| match s {
                        Selection::Entity(u) => doc.map.entity(u).filter(|e| e.kind == EntityKind::Prop && p.ws.project.db.prop(&e.def).is_some_and(|d| d.use_spot.is_some())).map(|e| e.uid),
                        _ => None,
                    });
                    match p.ws.add_stop(uid, tile, seat) {
                        Ok(said) => p.ws.set_status(format!("Added {}: click on for more, Esc ends", said.split_once(": ").map_or(said.as_str(), |s| s.1))),
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
            }
            // Alt+drag: a region of tiles, with whatever is on them (copied with its ground).
            if self.tool == Tool::Select && mods.alt {
                self.drag = Some(Drag::Region { from: tile });
                return;
            }
            match self.tool {
                Tool::Select | Tool::Zones => {
                    let stack = if self.tool == Tool::Zones { self.zones_at(p.ws, &doc.map, at) } else { self.things_at(p.ws, &doc.map, at) };
                    // A zone or a piece of scenery that isn't selected is picked by a click; a
                    // drag from it draws (a box, a new zone) as on empty ground, so that a house
                    // or a big zone isn't moved by a drag meant for something else.
                    let lone_zone = stack.first().copied().filter(|s| matches!(s, Selection::Zone(_) | Selection::Scenery(_)) && !self.sel.contains(s));
                    // (Ctrl or Shift on one already selected: a click takes it out, a drag moves the
                    // selection snapped by those keys.)
                    let toggle = stack.first().copied().filter(|f| add && self.sel.contains(f) && !matches!(f, Selection::Zone(_)));
                    match stack.first().copied().filter(|_| lone_zone.is_none() || add) {
                        Some(first) if add && toggle.is_none() => match self.sel.iter().position(|x| *x == first) {
                            Some(k) => drop(self.sel.remove(k)),
                            None => self.sel.push(first),
                        },
                        Some(first) => {
                            // A press on one of the selected moves them all; else the front one
                            // is selected (and a click without a drag goes on to what is behind).
                            let hit = stack.iter().copied().find(|s| self.sel.contains(s));
                            if hit.is_none() {
                                self.sel = vec![first];
                            } else if self.sel.len() == 1 && stack.len() > 1 && toggle.is_none() {
                                self.cycle = Some(stack.clone());
                            }
                            let lead = hit.unwrap_or(first);
                            let mut origs: Vec<(Selection, Vec2)> = self
                                .sel
                                .iter()
                                .filter_map(|s| match s {
                                    Selection::Entity(u) => doc.map.entity(*u).map(|e| (*s, vec2(e.x, e.y))),
                                    Selection::Zone(u) => doc.map.zones.iter().find(|z| z.uid == *u).map(|z| (*s, vec2(z.x as f32, z.y as f32))),
                                    Selection::Scenery(d) => Some((*s, vec2(d.x as f32, d.y as f32))),
                                    _ => None,
                                })
                                .collect();
                            let grab = match lead {
                                Selection::Entity(u) => doc.map.entity(u).map_or(Vec2::ZERO, |e| world - vec2(e.x, e.y)),
                                Selection::Scenery(d) => world - vec2(d.x as f32, d.y as f32),
                                _ => Vec2::ZERO,
                            };
                            // (The lead goes first: a single thing snaps to the grid by itself.)
                            origs.sort_by_key(|(s, _)| *s != lead);
                            self.drag = p.ws.snap_map().map(|before| Drag::Move { from: world, grab, origs, before, moved: false, toggle });
                        }
                        None if self.tool == Tool::Zones => self.drag = Some(Drag::NewZone { from: tile, at, pick: lone_zone }),
                        None => {
                            if !add {
                                self.sel.clear();
                            }
                            self.drag = Some(Drag::Box { from: at, pick: lone_zone });
                        }
                    }
                }
                Tool::Place => self.place_press(p, world, tile, at),
                Tool::Build => self.build_press(p, world, tile),
                Tool::Terrain => self.terrain_press(p, world),
                Tool::Collision => {
                    let value = if mods.shift { CollisionOverride::Auto } else { CollisionOverride::Solid } as u8;
                    if let Some(doc) = &mut p.ws.doc {
                        doc.begin_stroke();
                        doc.paint_collision(tile.0, tile.1, value);
                    }
                    self.drag = Some(Drag::Paint { last: tile, value });
                }
            }
        }
        // The Collision tool's right button opens tiles.
        if self.tool == Tool::Collision && self.drag.is_none() && rpressed && over {
            if let Some(doc) = &mut p.ws.doc {
                doc.begin_stroke();
                doc.paint_collision(tile.0, tile.1, CollisionOverride::Walkable as u8);
            }
            self.drag = Some(Drag::Paint { last: tile, value: CollisionOverride::Walkable as u8 });
        }
        // Right-click with the Place tool stops placing; with the Terrain tool it picks the
        // material under the pointer.
        if self.tool == Tool::Place && rpressed && over {
            self.place = None;
        }
        if self.tool == Tool::Build && rpressed && over {
            self.build_right(p, world, tile);
        }
        if let (Some(uid), true) = (self.route_edit, rpressed && over) {
            if !p.ws.remove_waypoint(uid) {
                p.ws.set_status("It has no waypoint left");
            }
        }
        if let (Some(uid), true) = (self.stops_edit, rpressed && over) {
            if !p.ws.remove_stop(uid) {
                p.ws.set_status("It has no stop left");
            }
        }
        if self.tool == Tool::Terrain && rpressed && over {
            match p.ws.ground_at(world) {
                Some(m) => {
                    p.ws.set_status(format!("Material: {m}"));
                    self.material = Some(m);
                }
                None => p.ws.set_status("No painted ground here"),
            }
        }

        let held = down || (rdown && matches!(self.drag, Some(Drag::Paint { .. })));
        match self.drag.take() {
            Some(Drag::Move { from, grab, mut origs, before, mut moved, toggle }) if held => {
                moved |= (look.to_screen(world) - look.to_screen(from)).length() >= 4.0 * ppp;
                if moved {
                    let d = (tile_of(world).0 - tile_of(from).0, tile_of(world).1 - tile_of(from).1);
                    // One thing alone snaps as it does when it is placed (0.42: a prop that doesn't keep
                    // to the grid and scenery go where they are dragged; Ctrl: on tiles, Ctrl+Shift:
                    // on half tiles, Shift: free).
                    let snap = Snap::of_keys(mods.shift, mods.command);
                    let snapped = match origs.as_slice() {
                        [(Selection::Entity(u), _)] => p.ws.doc.as_ref().and_then(|doc| doc.map.entity(*u)).map(|e| p.ws.snap_feet(e.kind, &e.def, world - grab, snap)),
                        [(Selection::Scenery(dec), _)] => {
                            let prop = p.ws.doc.as_ref().and_then(|doc| doc.map.decor_defs.get(dec.def as usize).cloned()).unwrap_or_default();
                            Some(match snap {
                                Snap::Own => p.ws.scenery_spot(&prop, world - grab + vec2(0.0, -0.5)),
                                other => p.ws.scenery_spot_with(&prop, world - grab, other),
                            })
                        }
                        _ => None,
                    };
                    // (Several things: by whole tiles, or to the pixel when they all go anywhere or
                    // Shift says so; half tiles with Ctrl+Shift.)
                    let free = |s: &Selection| p.ws.doc.as_ref().is_some_and(|doc| match s {
                        Selection::Entity(u) => doc.map.entity(*u).is_some_and(|e| e.kind == EntityKind::Prop && p.ws.project.db.prop(&e.def).is_some_and(|q| !q.keeps_grid())),
                        Selection::Scenery(dec) => doc.map.decor_defs.get(dec.def as usize).and_then(|id| p.ws.project.db.prop(id)).is_some_and(|q| q.snap == 0),
                        _ => false,
                    });
                    let step = match snap {
                        Snap::Free => Some(Vec2::ONE),
                        Snap::Own if origs.iter().all(|(s, _)| free(s)) => Some(Vec2::ONE),
                        Snap::Half => Some(Vec2::splat(ts / 2.0)),
                        _ => None,
                    };
                    let by = step.map_or(vec2(d.0 as f32, d.1 as f32) * ts, |q| ((world - from) / q).round() * q);
                    if let Some(doc) = &mut p.ws.doc {
                        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
                        for (s, orig) in origs.iter_mut() {
                            let to = snapped.unwrap_or(*orig + by);
                            let to = vec2(to.x.clamp(0.0, mw as f32 * ts), to.y.clamp(0.0, mh as f32 * ts));
                            match s {
                                Selection::Entity(u) => {
                                    if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == *u) {
                                        (e.x, e.y) = (to.x, to.y);
                                    }
                                }
                                Selection::Zone(u) => {
                                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == *u) {
                                        z.x = (orig.x as i32 + d.0).clamp(0, (mw - z.w as i32).max(0)) as u32;
                                        z.y = (orig.y as i32 + d.1).clamp(0, (mh - z.h as i32).max(0)) as u32;
                                    }
                                }
                                Selection::Scenery(cur) => {
                                    // (Scenery is told by what it is: the selection follows it.)
                                    let new = Decor { x: to.x as i32, y: to.y as i32, ..*cur };
                                    if let Some(x) = doc.map.decor.iter_mut().find(|x| **x == *cur) {
                                        *x = new;
                                        *cur = new;
                                    }
                                }
                                _ => {}
                            }
                        }
                        doc.overview.decor_stale = true;
                    }
                    self.sel = origs.iter().map(|o| o.0).collect();
                }
                self.drag = Some(Drag::Move { from, grab, origs, before, moved, toggle });
            }
            Some(Drag::Move { before, moved, origs, toggle, .. }) => {
                if let (false, Some(t)) = (moved, toggle) {
                    self.sel.retain(|s| *s != t);
                } else if moved {
                    let label = match origs.as_slice() {
                        [(one, _)] => format!("Move {}", p.ws.describe_object(*one)),
                        many => format!("Move {} things", many.len()),
                    };
                    p.ws.commit_map(*before, &label);
                } else if let Some(stack) = self.cycle.take() {
                    // A click on what was selected already: the next thing under the pointer.
                    let k = stack.iter().position(|s| self.sel.contains(s)).unwrap_or(0);
                    self.sel = vec![stack[(k + 1) % stack.len()]];
                }
            }
            Some(Drag::Resize { uid, fixed, before }) if held => {
                // (The corner under the pointer: the nearest tile line.)
                let corner = ((world.x / ts).round() as i32, (world.y / ts).round() as i32);
                if let Some(doc) = &mut p.ws.doc {
                    let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
                    let (x0, x1) = (corner.0.min(fixed.0).clamp(0, mw - 1), corner.0.max(fixed.0).clamp(1, mw));
                    let (y0, y1) = (corner.1.min(fixed.1).clamp(0, mh - 1), corner.1.max(fixed.1).clamp(1, mh));
                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
                        (z.x, z.y, z.w, z.h) = (x0 as u32, y0 as u32, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
                    }
                }
                self.drag = Some(Drag::Resize { uid, fixed, before });
            }
            Some(Drag::Resize { uid, before, .. }) => {
                let label = format!("Size zone {}", p.ws.describe_object(Selection::Zone(uid)));
                p.ws.commit_map(*before, &label);
            }
            Some(Drag::Box { from, pick }) if held => self.drag = Some(Drag::Box { from, pick }),
            Some(Drag::Box { from, pick }) => {
                if (at - from).length() < 4.0 * ppp {
                    if let Some(pick) = pick {
                        self.sel = vec![pick];
                    }
                } else {
                    let r = Rect::new(from.x.min(at.x), from.y.min(at.y), (from.x - at.x).abs(), (from.y - at.y).abs());
                    if let Some(doc) = p.ws.doc.as_ref() {
                        let mut found: Vec<Selection> = Vec::new();
                        if self.picks.things && self.layers[2] {
                            found.extend(doc.map.entities.iter().filter(|e| r.contains(look.to_screen(vec2(e.x, e.y)))).map(|e| Selection::Entity(e.uid)));
                        }
                        if self.picks.scenery && self.layers[1] {
                            found.extend(doc.map.decor.iter().filter(|d| r.contains(look.to_screen(vec2(d.x as f32, d.y as f32)))).map(|d| Selection::Scenery(*d)));
                        }
                        if self.opts.zones && self.picks.zones {
                            found.extend(doc.map.zones.iter().filter(|z| r.contains(look.to_screen(z.pixel_rect(ts).center()))).map(|z| Selection::Zone(z.uid)));
                        }
                        let (hidden, locked) = (p.ws.view_marks(name, false), p.ws.view_marks(name, true));
                        found.retain(|s| !hidden.has(&doc.map, s) && !locked.has(&doc.map, s));
                        for s in found {
                            if !self.sel.contains(&s) {
                                self.sel.push(s);
                            }
                        }
                    }
                }
            }
            Some(Drag::Region { from }) if held => self.drag = Some(Drag::Region { from }),
            Some(Drag::Region { from }) => {
                if let Some(doc) = p.ws.doc.as_ref() {
                    let (x, y, w, h) = rect_of(from, tile);
                    let (x0, y0) = (x.max(0), y.max(0));
                    let (x1, y1) = ((x + w).min(doc.map.width as i32), (y + h).min(doc.map.height as i32));
                    if x1 > x0 && y1 > y0 {
                        self.sel = vec![Selection::Region((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))];
                    }
                }
            }
            Some(Drag::NewZone { from, at: start, pick }) if held => self.drag = Some(Drag::NewZone { from, at: start, pick }),
            Some(Drag::NewZone { from, at: start, pick }) => match pick.filter(|_| (at - start).length() < 4.0 * ppp) {
                Some(pick) => self.sel = vec![pick],
                None => match self.zone_of_kind(p.ws).and_then(|kind| p.ws.add_zone_shaped(kind, rect_of(from, tile), if self.zone_round { ZoneShape::Round } else { ZoneShape::Rectangle })) {
                    Ok(uid) => {
                        self.sel = vec![Selection::Zone(uid)];
                        self.transition_drawn(p, name, uid);
                    }
                    Err(e) => p.ws.set_status(e),
                },
            },
            Some(Drag::Paint { last, value }) if held => {
                if tile != last {
                    if let Some(doc) = &mut p.ws.doc {
                        for t in line(last, tile).into_iter().skip(1) {
                            doc.paint_collision(t.0, t.1, value);
                        }
                    }
                }
                self.drag = Some(Drag::Paint { last: tile, value });
            }
            Some(Drag::Paint { .. }) => {
                if let Some(doc) = &mut p.ws.doc {
                    doc.end_stroke();
                }
                p.ws.begin("Paint collision");
            }
            Some(Drag::Ground { last, value, mut cells }) if held => {
                if world.distance(last) >= 1.0 {
                    cells.extend(p.ws.ground_stroke(self.brush, last, world, value));
                    self.drag = Some(Drag::Ground { last: world, value, cells });
                } else {
                    self.drag = Some(Drag::Ground { last, value, cells });
                }
            }
            Some(Drag::Ground { value, cells, .. }) => {
                p.ws.ground_commit(cells, value);
            }
            Some(Drag::GroundShape { from, value }) if held => self.drag = Some(Drag::GroundShape { from, value }),
            Some(Drag::WaterWay { from }) if held => self.drag = Some(Drag::WaterWay { from }),
            Some(Drag::WaterWay { from }) => self.water_way_drawn(p, from, world),
            Some(Drag::Smooth { last, mut changes }) if held => {
                if world.distance(last) >= 1.0 {
                    changes.extend(p.ws.ground_smooth(self.brush, last, world));
                    self.drag = Some(Drag::Smooth { last: world, changes });
                } else {
                    self.drag = Some(Drag::Smooth { last, changes });
                }
            }
            Some(Drag::Smooth { changes, .. }) => {
                let n = p.ws.ground_commit_changes(changes, "Smooth the ground");
                p.ws.set_status(if n == 0 { "Nothing to round there: no painted edge under the brush, or it is round already".to_string() } else { format!("Rounded {n} cells") });
            }
            Some(Drag::GroundShape { from, value }) => {
                let cells = match self.ground_mode {
                    GroundMode::Rect => p.ws.ground_rect(self.brush, from, world, value),
                    m if m.round() => {
                        let brush = Brush { snap: self.brush.snap || mods.command, ..self.brush };
                        p.ws.ground_ellipse(brush, from, world, m == GroundMode::Circle, self.ground_ring, value)
                    }
                    _ => p.ws.ground_line(self.brush, from, world, value),
                };
                let n = p.ws.ground_commit(cells, value);
                p.ws.set_status(format!("Painted {n} cells"));
            }
            Some(Drag::Along { from, at: start }) if held => self.drag = Some(Drag::Along { from, at: start }),
            Some(Drag::Along { from, at: start }) => {
                // (Let go within a few pixels of where it went down: a click, a corner of a line put down by clicks.)
                let click = (at - start).length() < 4.0 * ppp;
                self.along_released(p, from, world, click, resp.double_clicked());
            }
            Some(Drag::Row { from }) if held => self.drag = Some(Drag::Row { from }),
            Some(Drag::Row { from }) => {
                if let Some((RefKind::Prop, prop)) = self.place.clone() {
                    let r = if p.ws.scenery_spot(&prop, from) == p.ws.scenery_spot(&prop, world) {
                        p.ws.place_scenery(&prop, from, self.place_layer, false, self.place_turn).map(|d| self.sel = vec![Selection::Scenery(d)])
                    } else {
                        p.ws.place_row(&prop, from, world, self.place_layer).map(|n| p.ws.set_status(format!("Placed a row of {n}")))
                    };
                    if let Err(e) = r {
                        p.ws.set_status(e);
                    }
                }
            }
            Some(Drag::Scatter { last, before }) if held => {
                let mut last = last;
                if let (Some((RefKind::Scatter, set)), true) = (self.place.clone(), world.distance(last) >= self.scatter_size * 0.5) {
                    self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                    p.ws.scatter(&set, world, self.scatter_size, self.seed);
                    if let Some(doc) = &mut p.ws.doc {
                        doc.overview.decor_stale = true;
                    }
                    last = world;
                }
                self.drag = Some(Drag::Scatter { last, before });
            }
            Some(Drag::Scatter { before, .. }) => {
                let name = self.place.as_ref().and_then(|(_, id)| p.ws.project.db.scatter_set(id)).map_or_else(String::new, |s| if s.name.is_empty() { s.id.clone() } else { s.name.clone() });
                p.ws.commit_map(*before, &format!("Scatter {name}"));
            }
            Some(Drag::Wall { last, from, before, pieces }) => {
                // The wall goes on to where the pointer is; let go, it is one step.
                let wall = self.build.wall.clone();
                let (mut last, mut pieces) = (last, pieces);
                if let (Some(l), Some(def)) = (last, p.ws.project.db.prop(&wall)) {
                    let to = build::wall_point(def, world, ts);
                    if to != l {
                        pieces += p.ws.wall_to(&wall, l, to);
                        last = Some(to);
                    }
                }
                if held {
                    self.drag = Some(Drag::Wall { last, from, before, pieces });
                } else {
                    if last.is_none() {
                        pieces += p.ws.wall_line(&wall, from, world);
                    }
                    let what = p.ws.def_label(EntityKind::Prop, &wall);
                    // (With a door chosen: the new wall's middle piece becomes it.)
                    let door = if self.build.wall_door.is_empty() || pieces == 0 { None } else { p.ws.door_in_new_wall(before.decor(), &self.build.wall_door) };
                    let with = if door.is_some() { " with a door" } else { "" };
                    p.ws.commit_map(*before, &format!("Build {pieces} pieces of {what}{with}"));
                    p.ws.set_status(if pieces == 0 { format!("{what} stands there already") } else { format!("Built {pieces} pieces of {what}{with}") });
                }
            }
            Some(Drag::BuildRect { from }) if held => self.drag = Some(Drag::BuildRect { from }),
            Some(Drag::BuildRect { from }) => {
                if (look.to_screen(world) - look.to_screen(from)).length() < 4.0 * ppp {
                    p.ws.set_status("Drag a rectangle: from one corner to the other");
                } else {
                    let r = build::drag_rect(from, world, ts);
                    let b = &self.build;
                    let done = match b.mode {
                        BuildMode::Room if b.round => p.ws.build_round_room(r, &b.wall, &b.floor),
                        BuildMode::Room => p.ws.build_room_with(r, &b.wall, &b.floor, b.all_sides, b.room_roof.then_some((b.style.as_str(), b.roof)), if b.all_sides { &b.room_door } else { "" }, if b.all_sides { &b.room_window } else { "" }),
                        BuildMode::House if b.round => p.ws.build_round_house(r, &b.style, b.storeys, b.round_roof),
                        BuildMode::House => p.ws.build_house(r, &b.style, b.storeys),
                        _ => p.ws.build_roof(&build::tiles_in(r, ts), &b.style, b.roof, &b.wall),
                    };
                    p.ws.set_status(done.unwrap_or_else(|e| e));
                }
            }
            Some(Drag::RoofPaint { clearing }) if held => {
                if clearing {
                    self.build.cells.remove(&tile);
                } else if p.ws.doc.as_ref().is_some_and(|d| d.map.in_bounds(tile.0, tile.1)) {
                    self.build.cells.insert(tile);
                }
                self.drag = Some(Drag::RoofPaint { clearing });
            }
            Some(Drag::RoofPaint { .. }) => {}
            Some(Drag::Spot { uid, spot, before }) if held => {
                p.ws.set_spot(uid, spot, tile);
                self.drag = Some(Drag::Spot { uid, spot, before });
            }
            Some(Drag::Spot { uid, spot, before }) => {
                let label = p.ws.spot_label(uid, spot);
                p.ws.commit_map(*before, &label);
            }
            Some(Drag::Pan) | None => {}
        }
        let _ = released;

        // A double click opens what was clicked: a thing's definition, a portal's other side.
        if resp.double_clicked() && self.tool == Tool::Select {
            if let (Some(doc), Some(first)) = (p.ws.doc.as_ref(), self.sel.first()) {
                match first {
                    Selection::Entity(u) => {
                        if let Some(e) = doc.map.entity(*u) {
                            p.asks.push(Ask::OpenDef(kind_ref(e.kind), e.def.clone()));
                        }
                    }
                    Selection::Zone(u) => {
                        if let Some(ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. }) = doc.map.zones.iter().find(|z| z.uid == *u).map(|z| &z.kind) {
                            if !target_map.is_empty() {
                                p.asks.push(Ask::OpenMap(target_map.clone()));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The Place tool's press: what is picked is put down.
    fn place_press(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32), at: Vec2) {
        self.sel.clear();
        let Some((kind, id)) = self.place.clone() else {
            p.ws.set_status("Pick what to place in the list on the left first");
            return;
        };
        if kind == RefKind::Prop && self.place_along {
            // (Put down when the button goes up: the line's pieces are shown meanwhile.)
            self.drag = Some(Drag::Along { from: self.along_end(p.ws, world), at });
            return;
        }
        let r = match kind {
            RefKind::Structure => p.ws.place_structure(&id, tile).map(|made| self.sel = made.into_iter().map(Selection::Entity).collect()),
            RefKind::Scatter => {
                let Some(before) = p.ws.snap_map() else { return };
                self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                p.ws.scatter(&id, world, self.scatter_size, self.seed);
                self.drag = Some(Drag::Scatter { last: world, before });
                Ok(())
            }
            RefKind::Prop if !p.ws.prop_acts(&id) => {
                if p.ws.project.db.prop(&id).is_some_and(|d| d.snap > 0 && !build::hangs_on_wall(d)) {
                    // (On its own grid: a drag makes a row, put down when the button goes up.)
                    self.drag = Some(Drag::Row { from: world });
                    Ok(())
                } else {
                    self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let flip = self.place_flip && (self.seed >> 33) & 1 == 1;
                    // (Where it goes is the workspace's to say: a window onto the wall piece there.)
                    let at = match Snap::of_keys(self.shift, self.ctrl) {
                        Snap::Own => world,
                        snap => p.ws.scenery_spot_with(&id, world, snap),
                    };
                    p.ws.place_scenery_angled(&id, at, self.place_layer, flip, self.place_turn, self.place_angle).map(|d| self.sel = vec![Selection::Scenery(d)])
                }
            }
            _ => match entity_kind(kind) {
                Some(ek) => {
                    // (A wall torch onto the wall there, turned to its face.)
                    p.ws.place_entity_angled(ek, &id, world, Snap::of_keys(self.shift, self.ctrl), self.place_turn, self.place_angle).map(|uid| self.sel = vec![Selection::Entity(uid)])
                }
                None => Err(format!("a {} isn't placed on a map", kind.name())),
            },
        };
        if let Err(e) = r {
            p.ws.set_status(e);
        }
    }

    /// The Build tool's press.
    fn build_press(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32)) {
        self.sel.clear();
        self.build.defaults(&p.ws.project.db);
        let ts = p.ws.ts();
        match self.build.mode {
            BuildMode::Walls => {
                let Some(def) = p.ws.project.db.prop(&self.build.wall).filter(|d| build::is_wall(d)).cloned() else {
                    p.ws.set_status("Pick a wall in the list on the left first");
                    return;
                };
                let Some(before) = p.ws.snap_map() else { return };
                self.drag = Some(if self.shift {
                    Drag::Wall { last: None, from: world, before, pieces: 0 }
                } else {
                    let at = build::wall_point(&def, world, ts);
                    let pieces = p.ws.wall_to(&def.id, at, at);
                    Drag::Wall { last: Some(at), from: world, before, pieces }
                });
            }
            BuildMode::Room | BuildMode::House => self.drag = Some(Drag::BuildRect { from: world }),
            BuildMode::Roof => match self.build.roof_draw {
                RoofDraw::Rectangle => self.drag = Some(Drag::BuildRect { from: world }),
                RoofDraw::Paint => self.drag = Some(Drag::RoofPaint { clearing: self.build.cells.contains(&tile) }),
                RoofDraw::Fill => match p.ws.roof_fill(world) {
                    Ok(cells) => {
                        p.ws.set_status(format!("Marked {} tiles inside the walls: Build roof makes it", cells.len()));
                        self.build.cells.extend(cells);
                    }
                    Err(e) => p.ws.set_status(e),
                },
            },
            BuildMode::Doors => {
                let piece = match self.build.put {
                    build::Put::Door => &self.build.door,
                    build::Put::Window => &self.build.window,
                    build::Put::Gap => "",
                };
                let done = p.ws.put_opening(world, self.build.put, piece);
                p.ws.set_status(done.unwrap_or_else(|e| e));
            }
            BuildMode::Level => {
                let window = if self.build.level_up { self.build.room_window.clone() } else { String::new() };
                let done = p.ws.add_level(tile, self.build.level_up, &self.build.level_name, &window);
                if done.is_ok() {
                    self.build.level_name.clear();
                }
                p.ws.set_status(done.unwrap_or_else(|e| e));
            }
        }
    }

    /// The Build tool's right button: what was built is taken away again.
    fn build_right(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32)) {
        let done = match self.build.mode {
            BuildMode::Walls | BuildMode::Room => p.ws.take_wall(world),
            BuildMode::Doors => p.ws.take_opening(world, &self.build.wall),
            BuildMode::Roof if self.build.roof_draw != RoofDraw::Rectangle => {
                self.build.cells.remove(&tile);
                return;
            }
            _ => return,
        };
        p.ws.set_status(done.unwrap_or_else(|e| e));
    }

    /// A water's way dragged from `from` to `to` (a drag shorter than half a tile is a click: it
    /// picks the body of water for the panel's buttons).
    fn water_way_drawn(&mut self, p: &mut Parts, from: Vec2, to: Vec2) {
        use rustpg_engine::map::WaterFlow;
        if from.distance(to) >= p.ws.ts() * 0.5 {
            let r = p.ws.set_water_way(from, Some(WaterFlow::Toward(rustpg_engine::map::bearing(to - from))));
            if r.is_ok() {
                self.water_at = Some(from);
            }
            p.ws.set_status(r.unwrap_or_else(|e| e));
            return;
        }
        match p.ws.water_way_at(from) {
            None => {
                self.water_at = None;
                p.ws.set_status("There is no water there");
            }
            Some(way) => {
                self.water_at = Some(from);
                p.ws.set_status(water_way_said(way));
            }
        }
    }

    /// The Terrain tool's *Water's way*: the ways set on the map (an arrow downstream, a ring for
    /// still water), the body picked and the way being dragged (world pixels, `px` a screen pixel).
    fn draw_water_ways(&self, map: &rustpg_engine::map::Map, w: Vec2, px: f32) {
        use gfx::prelude::*;
        use rustpg_engine::map::WaterFlow;
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let (col, dim) = (Color::new(0.45, 0.85, 1.0, 1.0), Color::new(0.45, 0.85, 1.0, 0.25));
        let arrow = |a: Vec2, b: Vec2, col: Color| {
            draw_line(a.x, a.y, b.x, b.y, 3.0 * px, col);
            let d = (b - a).normalize_or_zero() * ts * 0.45;
            let side = vec2(-d.y, d.x) * 0.6;
            for h in [b - d + side, b - d - side] {
                draw_line(b.x, b.y, h.x, h.y, 3.0 * px, col);
            }
        };
        for way in &map.water_ways {
            let at = vec2(way.at.0, way.at.1) * ts;
            match way.way {
                WaterFlow::Still => {
                    draw_circle(at.x, at.y, ts * 0.6, dim);
                    draw_circle_lines(at.x, at.y, ts * 0.6, 3.0 * px, col);
                }
                WaterFlow::Toward(deg) => {
                    let d = rustpg_engine::map::compass(deg) * ts * 1.2;
                    arrow(at - d, at + d, col);
                }
            }
        }
        if let Some(at) = self.water_at {
            draw_circle_lines(at.x, at.y, ts * 0.25, 2.0 * px, Color::new(1.0, 1.0, 1.0, 1.0));
        }
        match &self.drag {
            Some(Drag::WaterWay { from }) if from.distance(w) >= ts * 0.5 => arrow(*from, w, Color::new(1.0, 1.0, 1.0, 1.0)),
            _ => draw_circle_lines(w.x, w.y, ts * 0.25, 1.5 * px, col),
        }
    }

    /// The roof over the tiles marked (*Build roof*, Enter).
    fn build_marked(&mut self, p: &mut Parts) {
        let b = &self.build;
        match p.ws.build_roof(&b.cells, &b.style, b.roof, &b.wall) {
            Ok(msg) => {
                self.build.cells.clear();
                p.ws.set_status(msg);
            }
            Err(e) => p.ws.set_status(e),
        }
    }

    /// The Terrain tool's press.
    fn terrain_press(&mut self, p: &mut Parts, world: Vec2) {
        // (Smoothing rounds whatever is painted: no material.)
        if self.ground_mode == GroundMode::Smooth {
            let changes = p.ws.ground_smooth(self.brush, world, world);
            self.drag = Some(Drag::Smooth { last: world, changes });
            return;
        }
        // (A water's way needs no material either.)
        if self.ground_mode == GroundMode::Water {
            self.drag = Some(Drag::WaterWay { from: world });
            return;
        }
        let Some(material) = self.material.clone() else {
            p.ws.set_status("Pick a material in the list on the left first");
            return;
        };
        let value = match p.ws.ground_value(if self.shift { "" } else { &material }) {
            Ok(v) => v,
            Err(e) => {
                p.ws.set_status(e);
                return;
            }
        };
        match self.ground_mode {
            GroundMode::Brush => {
                let cells = p.ws.ground_dab(self.brush, world, value);
                self.drag = Some(Drag::Ground { last: world, value, cells });
            }
            GroundMode::Line | GroundMode::Rect | GroundMode::Circle | GroundMode::Ellipse => self.drag = Some(Drag::GroundShape { from: world, value }),
            GroundMode::Smooth | GroundMode::Water => {}
            GroundMode::Fill => {
                let cells = p.ws.ground_fill(world, value);
                let n = p.ws.ground_commit(cells, value);
                p.ws.set_status(format!("Filled {n} cells"));
            }
        }
    }

    /// A transition zone was drawn: the first of a pair waits for its other side; the second,
    /// on another map, makes them each other's.
    fn transition_drawn(&mut self, p: &mut Parts, name: &str, uid: u32) {
        let Some(zone) = p.ws.doc.as_ref().and_then(|d| d.map.zones.iter().find(|z| z.uid == uid)).filter(|z| matches!(&z.kind, ZoneKind::Transition { target_map, .. } if target_map.is_empty())).map(|z| z.name.clone()) else { return };
        match p.link.clone().filter(|(map, zone)| p.ws.transition_waits(map, zone)) {
            Some((other, there)) if other != name => {
                // (The zone's own step gets its name before the link's two.)
                p.ws.history_frame(None);
                match p.ws.link_transitions((&other, &there), (name, &zone)) {
                    Ok(()) => {
                        *p.link = None;
                        p.ws.set_status(format!("{name} and {other} are linked: walking into one side arrives beside the other"));
                    }
                    // (The side just drawn is the first one then.)
                    Err(e) => {
                        *p.link = Some((name.to_string(), zone));
                        p.ws.set_status(format!("{e}: the zone drawn here waits for its other side now"));
                    }
                }
            }
            _ => {
                *p.link = Some((name.to_string(), zone));
                p.ws.set_status("Now open the map of its other side: its Zones tool is ready there to drag the Transition");
            }
        }
    }

    /// The Zones tool's kind as a zone starts with it.
    fn zone_of_kind(&self, ws: &Workspace) -> Result<ZoneKind, String> {
        let Some(Shape::Choice(variants)) = schema::zone().at("/kind").map(|n| n.shape()) else { return Err("zones have no kinds".into()) };
        let v = variants.iter().find(|v| v.name == self.zone_kind).ok_or_else(|| format!("\"{}\" is not a kind of zone", self.zone_kind))?;
        let mut kind: ZoneKind = serde_json::from_value(v.blank()).map_err(|e| e.to_string())?;
        // (What a blank one can't know: someone to spawn, and more than none of them.)
        if let ZoneKind::Spawner { character, count, .. } = &mut kind {
            *character = ws.project.db.characters.first().map(|c| c.id.clone()).unwrap_or_default();
            *count = (*count).max(1);
        }
        Ok(kind)
    }

    fn keys(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let k = ui.input(|i| {
            let plain = !i.modifiers.command && !i.modifiers.alt;
            let key = |k: egui::Key| plain && i.key_pressed(k);
            let tool = Tool::offered(name).find(|t| key(t.key()));
            let pan = vec2(i.key_down(egui::Key::ArrowRight) as i32 as f32 - i.key_down(egui::Key::ArrowLeft) as i32 as f32, i.key_down(egui::Key::ArrowDown) as i32 as f32 - i.key_down(egui::Key::ArrowUp) as i32 as f32);
            let size = key(egui::Key::CloseBracket) as i32 - key(egui::Key::OpenBracket) as i32;
            // R turns (0.42: what turns freely 15 degrees, Alt+R one; Shift+R back).
            let r = !i.modifiers.command && i.key_pressed(egui::Key::R);
            let turn = r.then(|| if i.modifiers.alt { 1 } else { 15 } * if i.modifiers.shift { -1 } else { 1 });
            (tool, key(egui::Key::G), turn, key(egui::Key::Delete) || key(egui::Key::Backspace), i.modifiers.command && i.key_pressed(egui::Key::D), key(egui::Key::Escape), key(egui::Key::Home), pan, i.stable_dt, size, key(egui::Key::Enter))
        });
        let (tool, grid, turn, delete, duplicate, escape, home, pan, dt, size, enter) = k;
        // (The window turns Ctrl+C, X and V into events of their own.)
        let clip = ui.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Copy => Some("copy"),
            egui::Event::Cut => Some("cut"),
            egui::Event::Paste(_) => Some("paste"),
            _ => None,
        }));
        if let Some(what) = clip {
            if what != "paste" && !self.sel.is_empty() {
                // (Something on the clipboard, so that Ctrl+V arrives here afterwards.)
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
            }
            self.act(p, name, what);
        }
        if enter && self.tool == Tool::Build && self.build.mode == BuildMode::Roof && !self.build.cells.is_empty() {
            self.build.make = true;
        }
        // *Along a line* by clicks: Enter places the corners, Backspace takes the last back, Esc lets go of them (below).
        let corners = !self.along_corners.is_empty();
        if enter && corners {
            self.along_done = true;
        }
        let delete = if corners && delete {
            self.along_corners.pop();
            false
        } else {
            delete
        };
        if size != 0 {
            // [ and ]: the brush's size.
            let ts = p.ws.ts();
            match self.tool {
                Tool::Terrain => self.brush.size = (self.brush.size + size as f32 * ts / 8.0).clamp(ts / 8.0, ts * 4.0),
                Tool::Place => self.scatter_size = (self.scatter_size + size as f32 * ts / 4.0).clamp(ts / 4.0, ts * 8.0),
                _ => {}
            }
        }
        if let Some(t) = tool {
            self.tool = t;
        }
        if grid {
            self.opts.grid = !self.opts.grid;
        }
        if let Some(step) = turn {
            if self.tool == Tool::Place && self.place.is_some() {
                // (What is about to be placed turns, not what was placed last.)
                self.turn_placing(p.ws, step);
            } else {
                self.turn_selection(p, name, step);
            }
        }
        if delete && !self.sel.is_empty() {
            self.act(p, name, "delete");
        }
        if duplicate && !self.sel.is_empty() {
            self.act(p, name, "duplicate");
        }
        if escape {
            // Esc: stop placing, else let go of the selection, else back to Select.
            if self.route_edit.is_some() || self.stops_edit.is_some() {
                self.route_edit = None;
                self.stops_edit = None;
            } else if corners {
                self.along_corners.clear();
                p.ws.set_status("The line's corners let go of");
            } else if self.tool == Tool::Place && self.place.is_some() {
                self.place = None;
            } else if self.tool == Tool::Build && !self.build.cells.is_empty() {
                self.build.cells.clear();
            } else if !self.sel.is_empty() {
                self.sel.clear();
            } else {
                self.tool = Tool::Select;
            }
        }
        if home {
            self.fit(p.ws, name);
        }
        if pan != Vec2::ZERO {
            let look = self.look();
            if let Some((c, z)) = self.cam {
                self.cam = Some((c + look.pan(pan * 600.0 * dt.min(0.05)), z));
            }
        }
    }

    fn context_menu(&mut self, p: &mut Parts, name: &str, resp: &egui::Response) {
        // (While waypoints are added the right button takes the last one away.)
        if self.tool != Tool::Select || self.route_edit.is_some() || self.stops_edit.is_some() {
            return;
        }
        // The right button selects what is under it (unless that is selected already).
        if resp.secondary_clicked() {
            if let (Some(doc), Some(w)) = (doc_of(p.ws, name), self.hover) {
                let ts = p.ws.ts();
                self.menu_tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
                let at = self.look().to_screen(w);
                let stack = self.things_at(p.ws, &doc.map, at);
                if !stack.iter().any(|s| self.sel.contains(s)) {
                    self.sel = stack.first().map(|s| vec![*s]).unwrap_or_default();
                }
            }
        }
        let mut act = None;
        let def = match (self.sel.as_slice(), doc_of(p.ws, name)) {
            ([Selection::Entity(u)], Some(doc)) => doc.map.entity(*u).map(|e| (kind_ref(e.kind), e.def.clone())),
            ([Selection::Scenery(d)], Some(doc)) => doc.map.decor_defs.get(d.def as usize).map(|id| (RefKind::Prop, id.clone())),
            _ => None,
        };
        let scenery = matches!(self.sel.as_slice(), [Selection::Scenery(_)]);
        let any = !self.sel.is_empty();
        let tile = self.menu_tile;
        let setup = {
            let setup = p.ws.test_setup();
            if setup == Default::default() { "No test setup yet: a new hero, nothing done".to_string() } else { format!("The test setup: {}", setup.summary()) }
        };
        let playable = !editor_core::structdoc::is_scratch(name);
        resp.context_menu(|ui| {
            if playable && ui.button("Play from here").on_hover_text(format!("A new game with the hero on tile {}, {}: the map's Map enter events run", tile.0, tile.1)).clicked() {
                p.asks.push(Ask::PlayHere(tile, false));
                ui.close();
            }
            if playable && ui.button("Play from here with the test setup").on_hover_text(format!("{}. A game in progress loaded here: the map's Map enter events don't run. The Play tab's State panel keeps a running game's state as the setup.", setup)).clicked() {
                p.asks.push(Ask::PlayHere(tile, true));
                ui.close();
            }
            if playable && ui.button("Test setup…").on_hover_text("What a test-play starts with: the hero's level, class and bag, flags, variables, quests, the hour, the party").clicked() {
                p.asks.push(Ask::TestSetup);
                ui.close();
            }
            if p.ws.clip.is_some() && ui.button("Paste here").on_hover_text("What was copied, on this tile (Ctrl+V: under the pointer)").clicked() {
                act = Some("paste here");
                ui.close();
            }
            if !any {
                return;
            }
            ui.separator();
            if ui.button("Copy").on_hover_text("Ctrl+C; pasted on this map or another").clicked() {
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
                act = Some("copy");
                ui.close();
            }
            if ui.button("Cut").on_hover_text("Ctrl+X").clicked() {
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
                act = Some("cut");
                ui.close();
            }
            if let Some((rk, id)) = &def {
                if ui.button("Edit definition").clicked() {
                    p.asks.push(Ask::OpenDef(*rk, id.clone()));
                    ui.close();
                }
                if ui.button("Find usages").on_hover_text("Where this definition is placed and named, on every map").clicked() {
                    p.asks.push(Ask::Usages(*rk, id.clone()));
                    ui.close();
                }
                if ui.button("Turn").clicked() {
                    act = Some("turn");
                    ui.close();
                }
                if scenery && ui.button("Make interactive").clicked() {
                    act = Some("interactive");
                    ui.close();
                }
            }
            if ui.button("Duplicate").clicked() {
                act = Some("duplicate");
                ui.close();
            }
            if ui.button("Delete").clicked() {
                act = Some("delete");
                ui.close();
            }
        });
        if let Some(act) = act {
            self.act(p, name, act);
        }
    }

    // ------------------------------------------------------------ drawing

    fn draw(&mut self, ws: &mut Workspace, name: &str) {
        if ws.gpu == editor_core::Gpu::No {
            return;
        }
        let started = std::time::Instant::now();
        // (The map is taken out while it is drawn: its overview is refreshed on the way.)
        let current = ws.doc.as_ref().is_some_and(|d| d.map.name == name);
        let Some(mut doc) = (if current { ws.doc.take() } else { ws.parked.remove(name) }) else { return };
        // The models the map shows, loaded side by side before it is drawn (the editor loads a
        // model when it is first shown: one by one as the drawing asks would take longer).
        let needs = rustpg_engine::runtime::needs::map_needs(&ws.project.db, &doc.map, true);
        if !ws.assets.models.all_loaded(&needs) {
            ws.assets.models.need(&needs);
        }
        if doc.overview.decor_stale {
            doc.overview.refresh_decor(&doc.map, &ws.assets, &ws.project.db);
        }
        {
            let ws = &*ws;
            let scene = self.scene(ws);
            let (w, h) = self.size;
            let mut screen = self.screen.take().unwrap_or_else(|| gfx::Screen::new(w, h, 1.0));
            screen.resize(w, h, 1.0);
            let mut input = std::mem::take(&mut self.input);
            gfx::with_screen(&mut screen, &mut input, || self.draw_map(&scene, ws, &mut doc));
            (self.screen, self.input) = (Some(screen), input);
        }
        if current {
            ws.doc = Some(doc);
        } else {
            ws.parked.insert(name.to_string(), doc);
        }
        self.draw_ms = started.elapsed().as_secs_f32() * 1000.0;
        if rustpg_engine::perf::first("editor first_map_tab") {
            rustpg_engine::perf::say(&format!("editor first_map_tab ms={:.1} took_ms={:.1} map={name}", rustpg_engine::perf::since_start_ms(), self.draw_ms));
            ws.perf_memory("first_map_tab");
        }
    }

    /// A picture of tiles of the map being worked on, as the game shows them: what an agent's
    /// `screenshot_map` asked for. (Names are not written into it: `get_map` has them.)
    pub fn shot(ws: &mut Workspace, spec: &editor_core::mcp::exec::ShotSpec) -> Result<rustpg_engine::imageio::Rgba, String> {
        Self::shot_with(ws, spec, Vec::new())
    }

    /// [`MapView::shot`] with `sel` selected (outlined as the map tab shows a selection).
    fn shot_with(ws: &mut Workspace, spec: &editor_core::mcp::exec::ShotSpec, sel: Vec<Selection>) -> Result<rustpg_engine::imageio::Rgba, String> {
        let Some((x, y, w, h)) = spec.rect else { return Err("a picture of the whole window is taken by the window, not of a map: ask for tiles".into()) };
        if ws.gpu == editor_core::Gpu::No {
            return Err("this editor has no graphics adapter: read the map with get_map instead".into());
        }
        let Some(name) = ws.doc.as_ref().map(|d| d.map.name.clone()) else { return Err("no map is open".into()) };
        let ts = ws.ts();
        let opts = ViewOpts { grid: spec.grid.unwrap_or(false), collision: spec.collision.unwrap_or(false), zones: spec.zones.unwrap_or(false), ..ViewOpts::default() };
        let mut view = MapView { opts, plain_grid: true, sel, ..Default::default() };
        // (A picture doesn't show a water field still being made.)
        view.ground.wait_for_water();
        // The picture's size for the tiles at the zoom asked for (room above for what stands
        // on the northern tiles), at most 2048 pixels a side.
        let (rw, rh) = (w as f32 * ts, h as f32 * ts);
        let full = |zoom: f32| vec2((rw + rh) * zoom / render::iso::UPRIGHT, (rw + rh) * 0.5 * zoom / render::iso::UPRIGHT + 3.0 * ts * zoom);
        let mut zoom = spec.zoom.unwrap_or(1.0).clamp(0.1, 4.0);
        let size = full(zoom);
        zoom *= (2048.0 / size.x.max(size.y)).min(1.0);
        let size = full(zoom);
        view.size = ((size.x.ceil() as u32).max(16), (size.y.ceil() as u32).max(16));
        // (The room above is taken from the middle: the tiles sit that much lower.)
        let center = vec2(x as f32 * ts + rw / 2.0, y as f32 * ts + rh / 2.0);
        view.cam = Some((center, zoom));
        let lift = view.look().pan(vec2(0.0, 1.5 * ts * zoom));
        view.cam = Some((center - lift, zoom));
        // (Figures' poses are made a few a frame: drawn again, with the frame's budget anew,
        // until no new pose was made. Else a figure shows a nearby moment of its pose.)
        let poses = |ws: &Workspace| ws.assets.models.made().1;
        for _ in 0..16 {
            let before = poses(ws);
            ws.assets.models.begin_frame();
            view.draw(ws, &name);
            if poses(ws) == before {
                break;
            }
        }
        let screen = view.screen.as_ref().ok_or("the map could not be drawn")?;
        let img = screen.texture().get_texture_data();
        Ok(rustpg_engine::imageio::Rgba { w: img.width as u32, h: img.height as u32, px: img.bytes })
    }

    fn draw_map(&mut self, scene: &Scene, ws: &Workspace, doc: &mut MapDoc) {
        use gfx::prelude::*;
        // What stands and is selected is outlined in the selection's colour, what a click would
        // select in white (what lies flat is framed below).
        let outlined = self.outlined(ws, &doc.map, scene.look);
        let scene = &Scene { outlined, ..*scene };
        let (ts, look) = (scene.ts(), scene.look);
        let cam = look.ground();
        let view = look.visible();
        let px = 1.0 / look.zoom;
        let time = get_time();
        clear_background(Color::from_rgba(32, 34, 40, 255));
        set_camera(&cam);

        let weather = if self.opts.weather { doc.map.weather } else { rustpg_engine::map::Weather::default() };
        let base = if self.opts.lighting { render::lighting::ambient(doc.map.lighting, self.opts.hour) } else { None };
        // Inside a building: the daylight through the windows, as the game has it (no shadows here).
        let indoors = doc.map.lighting.mode == rustpg_engine::map::LightMode::Indoors;
        render::scene3d::set_indoors(indoors);
        let inside = (indoors && base.is_some()).then(|| {
            let rooms = rustpg_engine::rooms::Rooms::of(&doc.map, scene.db);
            let windows = render::interior::map_windows(&doc.map, scene.db, &scene.assets.models, &rooms);
            let rain = if weather.active() && weather.kind == rustpg_engine::map::WeatherKind::Rain { weather.intensity } else { 0.0 };
            let middle = rooms.at(look.center);
            (render::interior::fills(&windows, &rooms, self.opts.hour, rain), render::interior::patches(&windows, &rooms, self.opts.hour, rain), render::interior::fill_of(&windows, middle, self.opts.hour, rain))
        });
        // (Nothing falls inside a building: the weather is outside, in the windows' light.)
        let weather = if indoors { rustpg_engine::map::Weather::default() } else { weather };
        // Lights only where it is dark (weather alone just tints the daylight), as in the game.
        let hidden = ws.view_marks(&doc.map.name, false);
        let hide = crate::scene::Hide { things: !self.layers[2], scenery: !self.layers[1], uids: hidden.entities.clone(), slots: hidden.slots(&doc.map) };
        let lighting = render::weather::tint_ambient(base, weather).map(|a| if base.is_some() { (a, scene.lights(&doc.map, &hide), scene.window_panes(&doc.map, &hide)) } else { (a, Vec::new(), Vec::new()) });
        let brightness = lighting.as_ref().map_or(1.0, |(c, ..)| (c.r + c.g + c.b) / 3.0);
        let (mw, mh) = (doc.map.width as f32 * ts, doc.map.height as f32 * ts);
        let bg = doc.map.background;
        draw_rectangle(0.0, 0.0, mw, mh, Color::from_rgba(bg[0], bg[1], bg[2], 255));
        // A structure's map: the tiles around its own are room for what hangs over its edge.
        let own = editor_core::structdoc::structure_of(&doc.map.name).map(|_| editor_core::structdoc::own_tiles(&doc.map)).map(|(x, y, w, h)| Rect::new(x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts));
        if let Some(o) = own {
            let dim = Color::from_rgba(32, 34, 40, 170);
            draw_rectangle(0.0, 0.0, mw, o.y, dim);
            draw_rectangle(0.0, o.y + o.h, mw, mh - o.y - o.h, dim);
            draw_rectangle(0.0, o.y, o.x, o.h, dim);
            draw_rectangle(o.x + o.w, o.y, mw - o.x - o.w, o.h, dim);
        }
        if self.opts.parallax {
            render::parallax::draw(scene.assets, &doc.map.parallax, false, view, time as f32);
        }
        let overview = render::visible_tiles(view, ts) > render::OVERVIEW_THRESHOLD;
        if overview {
            doc.overview.draw(&doc.map, ts);
        }
        let map = &doc.map;
        if !overview && self.layers[0] {
            // (The ground is part of the scene, with what lies on it: drawn from here until the
            // scene is collected, `render::scene3d::flats_begin`.)
            render::scene3d::ground(self.ground.scene_ground(map, scene.db, scene.assets, view));
            render::scene3d::flats_begin();
            for z in map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::FishingSpot { .. })) {
                render::fish::draw_shadows(z.pixel_rect(ts), z.shape == ZoneShape::Round, z.uid, time as f32, ts);
            }
        }
        // (In three dimensions the lamps light the scene's surfaces from their sides.)
        if let Some((ambient, lights, _)) = &lighting {
            render::scene3d::lamps(inside.as_ref().map_or(*ambient, |i| i.2), lights, ts, time);
        }
        if let Some((_, patches, _)) = &inside {
            render::scene3d::indoor(patches.clone(), Vec::new());
        }
        let ghosts = self.placing_ghosts(scene, ws);
        scene.draw_objects(map, view, overview, WHITE, matches!(self.tool, Tool::Terrain | Tool::Place), &hide, &ghosts);
        if self.opts.parallax {
            render::parallax::draw(scene.assets, &map.parallax, true, view, time as f32);
        }
        if let Some((ambient, lights, panes)) = lighting {
            let (fills, patches) = inside.as_ref().map_or((&[][..], &[][..]), |i| (&i.0[..], &i.1[..]));
            self.light_pass.get_or_insert_with(LightPass::new).draw_indoors(&cam, ambient, fills, patches, &lights, &panes, ts, time);
            // The lamps' streaks on the water, as the game draws them: after the light map.
            render::scene3d::draw_glow();
            set_camera(&cam);
        }
        if weather.active() && !overview {
            self.weather_fx.update(get_frame_time().min(0.05), weather, map.wind.blowing(map.lighting, weather), view, ts / 32.0);
            self.weather_fx.draw(weather, view, ts / 32.0, brightness);
        }

        // The tiles in view.
        let x0 = (view.x / ts).floor().max(0.0) as u32;
        let y0 = (view.y / ts).floor().max(0.0) as u32;
        let x1 = ((view.x + view.w) / ts).ceil().clamp(0.0, map.width as f32) as u32;
        let y1 = ((view.y + view.h) / ts).ceil().clamp(0.0, map.height as f32) as u32;
        let tile_px = ts * look.zoom;

        if (self.opts.collision || self.tool == Tool::Collision) && tile_px >= 3.0 {
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 * ts, y as f32 * ts);
                    match map.collision_at(x, y) {
                        CollisionOverride::Solid => draw_rectangle(fx, fy, ts, ts, Color::new(1.0, 0.1, 0.1, 0.55)),
                        CollisionOverride::Walkable => draw_rectangle(fx, fy, ts, ts, Color::new(0.2, 1.0, 0.3, 0.3)),
                        CollisionOverride::Auto => {}
                    }
                }
            }
            // The painted ground cell by cell (red: solid, yellow: low such as water), and the
            // hitboxes of solid scenery.
            if !map.ground.is_empty() && tile_px >= 8.0 {
                use rustpg_engine::ground::{MaterialTable, Walk, CELL, CELLS};
                let table = MaterialTable::new(&map.materials, scene.db);
                let c = CELL as f32;
                for cy in (y0 * CELLS) as i32..(y1 * CELLS) as i32 {
                    for cx in (x0 * CELLS) as i32..(x1 * CELLS) as i32 {
                        if map.collision_at(cx as u32 / CELLS, cy as u32 / CELLS) == CollisionOverride::Walkable {
                            continue;
                        }
                        match table.walk_of(map.ground.get(cx, cy)) {
                            Walk::Solid => draw_rectangle(cx as f32 * c, cy as f32 * c, c, c, Color::new(1.0, 0.2, 0.2, 0.3)),
                            Walk::Low => draw_rectangle(cx as f32 * c, cy as f32 * c, c, c, Color::new(1.0, 0.85, 0.1, 0.3)),
                            Walk::Walk => {}
                        }
                    }
                }
            }
            for d in &map.decor {
                let Some(prop) = map.decor_defs.get(d.def as usize).and_then(|id| scene.db.prop(id)).filter(|q| q.solid) else { continue };
                let [w, h] = if prop.turns() { prop.hitbox_facing(d.facing()) } else { prop.hitbox };
                let r = Rect::new(d.x as f32 - w / 2.0, d.y as f32 - h, w, h);
                if r.overlaps(&view) {
                    let c = if prop.low { Color::new(1.0, 0.85, 0.1, 0.9) } else { Color::new(1.0, 0.2, 0.2, 0.9) };
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, c);
                }
            }
            // The edges thin walls cut (0.41): their tiles are walked, the step across the side
            // isn't (as the game plans routes: `decor::thin_wall_edges`): a line on that side.
            let edges = rustpg_engine::decor::thin_wall_edges(map, scene.db, &[]);
            let edge = Color::new(1.0, 0.3, 0.05, 1.0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let e = edges[(y * map.width + x) as usize];
                    let (fx, fy) = (x as f32 * ts, y as f32 * ts);
                    if e & rustpg_engine::decor::EDGE_S != 0 {
                        draw_line(fx, fy + ts, fx + ts, fy + ts, 6.0 * px, edge);
                    }
                    if e & rustpg_engine::decor::EDGE_E != 0 {
                        draw_line(fx + ts, fy, fx + ts, fy + ts, 6.0 * px, edge);
                    }
                }
            }
        }
        if self.opts.grid && tile_px >= 8.0 {
            let (c, width) = if self.plain_grid { (Color::new(1.0, 1.0, 1.0, 0.45), 1.5 * px) } else { (Color::new(1.0, 1.0, 1.0, 0.1), px) };
            for x in x0..=x1 {
                draw_line(x as f32 * ts, y0 as f32 * ts, x as f32 * ts, y1 as f32 * ts, width, c);
            }
            for y in y0..=y1 {
                draw_line(x0 as f32 * ts, y as f32 * ts, x1 as f32 * ts, y as f32 * ts, width, c);
            }
        }
        if let Some(o) = own {
            draw_rectangle_lines(o.x, o.y, o.w, o.h, 2.0 * px, Color::new(1.0, 1.0, 1.0, 0.45));
        }
        if self.opts.zones {
            for z in map.zones.iter().filter(|z| !hidden.zones.contains(&z.uid)) {
                let c = zone_color(&z.kind);
                let selected = self.sel.contains(&Selection::Zone(z.uid));
                draw_zone(z, ts, Some(Color::new(c.r, c.g, c.b, if selected { 0.34 } else { 0.2 })), if selected { 3.0 * px } else { 1.5 * px }, if selected { YELLOW } else { c });
            }
            for e in rustpg_engine::map::Edge::ALL {
                if let Some(r) = map.edges.strip_rect(e, map.width, map.height, ts) {
                    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.2, 1.0, 0.4, 0.18));
                }
            }
        }

        // The selection: the outline round what stands (drawn by the scene, its line laid now), a
        // frame round what lies flat, and what blocks the way under a single one; a region of
        // tiles as a frame on the ground.
        render::scene3d::draw_outline();
        set_camera(&cam);
        for s in &self.sel {
            if let Selection::Region((x, y, w, h)) = *s {
                let (x, y, w, h) = (x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts);
                draw_rectangle(x, y, w, h, Color::new(1.0, 0.9, 0.3, 0.12));
                draw_rectangle_lines(x, y, w, h, 3.0 * px, YELLOW);
            }
            if let Selection::Scenery(d) = s {
                let (r, flat) = scene.decor_rect(map, d);
                if flat {
                    draw_rectangle_lines(r.x - px, r.y - px, r.w + 2.0 * px, r.h + 2.0 * px, 2.0 * px, SELECTED);
                }
            }
            let Selection::Entity(uid) = s else { continue };
            let Some(e) = map.entity(*uid) else { continue };
            if self.sel.len() == 1 {
                if let Some(hb) = scene.entity_hitbox(e) {
                    draw_rectangle(hb.x, hb.y, hb.w, hb.h, Color::new(1.0, 0.5, 0.1, 0.25));
                    draw_rectangle_lines(hb.x, hb.y, hb.w, hb.h, 1.5 * px, ORANGE);
                }
            }
            if lies_flat(scene, e) {
                let r = scene.entity_rect(e);
                scene.standing(vec2(e.x, e.y), || draw_rectangle_lines(r.x - px, r.y - px, r.w + 2.0 * px, r.h + 2.0 * px, 2.0 * px, SELECTED));
            }
        }

        // The selected character's patrol route (joined waypoints, an arrow the way it walks)
        // and daily schedule (dashed, in the order of the hours); the labels are egui's.
        if let [Selection::Entity(uid)] = self.sel.as_slice() {
            if let Some(e) = map.entity(*uid) {
                let mid = |x: i32, y: i32| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
                if let Some(r) = &e.patrol {
                    let col = Color::new(0.3, 0.95, 1.0, 0.85);
                    let n = r.points.len();
                    let closes = r.mode == rustpg_engine::entity::PatrolMode::Loop && n > 2;
                    for k in 0..n.saturating_sub(1) + usize::from(closes) {
                        let (a, b) = (mid(r.points[k].0, r.points[k].1), mid(r.points[(k + 1) % n].0, r.points[(k + 1) % n].1));
                        draw_line(a.x, a.y, b.x, b.y, 2.0 * px, col);
                        let (m, d) = (a.lerp(b, 0.5), (b - a).normalize_or_zero() * 6.0 * px);
                        let nrm = vec2(-d.y, d.x);
                        draw_triangle(m + d, m - d + nrm, m - d - nrm, col);
                    }
                    for p in &r.points {
                        let q = mid(p.0, p.1);
                        draw_circle(q.x, q.y, 5.0 * px, Color::new(0.05, 0.2, 0.3, 0.9));
                        draw_circle_lines(q.x, q.y, 5.0 * px, 1.5 * px, col);
                    }
                }
                let mut stops: Vec<&rustpg_engine::entity::ScheduleStop> = e.schedule.iter().filter(|s| s.map.is_empty() || s.map == map.name).collect();
                stops.sort_by(|a, b| a.hour.total_cmp(&b.hour));
                let col = Color::new(1.0, 0.72, 0.25, 0.85);
                let n = stops.len();
                for k in 0..if n > 2 { n } else { n.saturating_sub(1) } {
                    let (a, b) = (mid(stops[k].x, stops[k].y), mid(stops[(k + 1) % n].x, stops[(k + 1) % n].y));
                    let (len, dir) = (a.distance(b), (b - a).normalize_or_zero());
                    let mut d = 0.0;
                    while d < len {
                        let (p0, p1) = (a + dir * d, a + dir * (d + 7.0 * px).min(len));
                        draw_line(p0.x, p0.y, p1.x, p1.y, 2.0 * px, col);
                        d += 12.0 * px;
                    }
                }
                for s in &stops {
                    let q = mid(s.x, s.y);
                    draw_circle(q.x, q.y, 4.0 * px, col);
                }
            }
        }

        // A cut-scene's moment: each actor where it is then (a walker's ring thin). (The
        // camera's frame is the screen's, drawn with the names.)
        if let Some(scrub) = &self.scrub {
            let col = Color::new(1.0, 0.55, 0.85, 1.0);
            for (_, t, walking) in &scrub.actors {
                let c = vec2((t.x + 0.5) * ts, (t.y + 0.5) * ts);
                draw_circle(c.x, c.y, 14.0 * px.max(1.0 / 3.0), Color::new(0.3, 0.05, 0.25, 0.55));
                draw_circle_lines(c.x, c.y, 14.0 * px.max(1.0 / 3.0), if *walking { 2.0 } else { 3.5 } * px, col);
            }
        }

        // The tiles marked for a roof, with their outline.
        if self.tool == Tool::Build && self.build.mode == BuildMode::Roof {
            let (cells, col) = (&self.build.cells, Color::new(1.0, 0.85, 0.2, 0.9));
            for &(x, y) in cells {
                let (cx, cy) = (x as f32 * ts, y as f32 * ts);
                draw_rectangle(cx, cy, ts, ts, Color::new(0.85, 0.35, 0.25, 0.35));
                for (n, a, b) in [((x, y - 1), (cx, cy), (cx + ts, cy)), ((x, y + 1), (cx, cy + ts), (cx + ts, cy + ts)), ((x - 1, y), (cx, cy), (cx, cy + ts)), ((x + 1, y), (cx + ts, cy), (cx + ts, cy + ts))] {
                    if !cells.contains(&n) {
                        draw_line(a.0, a.1, b.0, b.1, 2.0 * px, col);
                    }
                }
            }
        }

        // What the tool is about to do.
        if let Some(w) = self.hover {
            let tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
            let (fx, fy) = (tile.0 as f32 * ts, tile.1 as f32 * ts);
            match (&self.drag, self.tool) {
                (Some(Drag::Region { from }), _) => {
                    let (rx, ry, rw, rh) = rect_of(*from, tile);
                    draw_rectangle(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, Color::new(1.0, 0.9, 0.3, 0.16));
                    draw_rectangle_lines(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, 2.0 * px, YELLOW);
                }
                (Some(Drag::NewZone { from, .. }), _) => {
                    let (rx, ry, rw, rh) = rect_of(*from, tile);
                    if self.zone_round {
                        // (The rectangle faintly, the round zone in it.)
                        draw_rectangle_lines(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, px, Color::new(0.35, 0.75, 1.0, 0.5));
                    }
                    let shape = if self.zone_round { ZoneShape::Round } else { ZoneShape::Rectangle };
                    let new = rustpg_engine::map::Zone { uid: 0, name: String::new(), x: rx.max(0) as u32, y: ry.max(0) as u32, w: rw as u32, h: rh as u32, kind: ZoneKind::Trigger, triggers: Vec::new(), loot: None, shape };
                    draw_zone(&new, ts, Some(Color::new(0.35, 0.75, 1.0, 0.18)), 2.0 * px, SKYBLUE);
                }
                (_, Tool::Place) => {
                    let ghost = crate::scene::GHOST;
                    match &self.place {
                        Some((RefKind::Structure, id)) => {
                            if let Some(def) = scene.db.structure(id) {
                                let (ox, oy) = (tile.0 - (def.w as i32 - 1) / 2, tile.1 - (def.h as i32 - 1) / 2);
                                draw_ghost(&mut self.ghost, scene, def, (ox, oy));
                                set_camera(&cam);
                                draw_rectangle_lines(ox as f32 * ts, oy as f32 * ts, def.w as f32 * ts, def.h as f32 * ts, 2.0 * px, Color::new(0.4, 1.0, 0.55, 0.8));
                            }
                        }
                        Some((RefKind::Scatter, _)) => draw_circle_lines(w.x, w.y, self.scatter_size, 1.5 * px, Color::new(0.4, 1.0, 0.5, 1.0)),
                        // *Along a line* (0.43): the line as it will be placed (the corners clicked, the rubber band to the
                        // pointer; held to rows and columns for what keeps quarter turns) and the pieces where they will
                        // stand, at their real angle.
                        Some((RefKind::Prop, id)) if self.place_along => {
                            let to = self.along_end(ws, w);
                            let from = match &self.drag {
                                Some(Drag::Along { from, .. }) => Some(*from),
                                _ => None,
                            };
                            let line = self.along_line(ws, id, from, to);
                            if let Some(def) = scene.db.prop(id) {
                                if line.len() >= 2 && line.windows(2).any(|q| q[0].distance(q[1]) >= 1.0) {
                                    let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
                                    if let Ok(pieces) = ws.along_pieces(id, &line, self.along_step_px(ws), turn) {
                                        // (The pieces themselves are in the scene: `placing_ghosts`. Each one's turned
                                        // footprint here, where it will block.)
                                        for piece in &pieces {
                                            let facing = rustpg_engine::decor::turn_facing(if def.turns() { rustpg_engine::decor::split_degrees(piece.degrees).0 } else { 0 });
                                            let middle = rustpg_engine::decks::prop_middle(def, piece.feet, facing, false);
                                            let (sin, cos) = (piece.degrees as f32).to_radians().sin_cos();
                                            let [hw, hh] = [def.hitbox[0] / 2.0, def.hitbox[1] / 2.0];
                                            let corner = |x: f32, y: f32| middle + vec2(x * cos - y * sin, x * sin + y * cos);
                                            let c = [corner(-hw, -hh), corner(hw, -hh), corner(hw, hh), corner(-hw, hh)];
                                            for k in 0..4 {
                                                let (a, b) = (c[k], c[(k + 1) % 4]);
                                                draw_line(a.x, a.y, b.x, b.y, 1.0 * px, Color::new(1.0, 0.9, 0.2, 0.9));
                                            }
                                        }
                                    }
                                }
                                // The line itself: the parts set solid, the one to the pointer fainter; a ring at each corner.
                                for (k, q) in line.windows(2).enumerate() {
                                    let set = k + 1 < self.along_corners.len() || (self.along_corners.is_empty() && from.is_some());
                                    draw_line(q[0].x, q[0].y, q[1].x, q[1].y, 2.0 * px, if set { YELLOW } else { Color::new(1.0, 0.9, 0.2, 0.6) });
                                }
                                for q in &line {
                                    draw_circle_lines(q.x, q.y, 3.0 * px, 1.5 * px, YELLOW);
                                }
                            }
                        }
                        Some((RefKind::Prop, id)) if !ws.prop_acts(id) => {
                            if scene.db.prop(id).is_some() {
                                // (A window goes onto the wall piece under the pointer, turned to its face.)
                                let at = self.scenery_ghost_spot(ws, id, w).0;
                                if let Some(Drag::Row { from }) = &self.drag {
                                    // The row runs along the longer way, as it will be put down.
                                    let a = ws.scenery_spot(id, *from);
                                    let b = if (at.x - a.x).abs() >= (at.y - a.y).abs() { vec2(at.x, a.y) } else { vec2(a.x, at.y) };
                                    draw_line(a.x, a.y, b.x, b.y, 3.0 * px, YELLOW);
                                }
                                // (The prop itself is in the scene: `placing_ghosts`.)
                                draw_circle_lines(at.x, at.y, 3.0 * px, 1.5 * px, YELLOW);
                            }
                        }
                        Some((kind, def)) => {
                            if let Some(ek) = entity_kind(*kind) {
                                // (A wall torch on the wall under the pointer, turned to its face.)
                                let (feet, facing) = ws.entity_place(ek, def, w, Snap::of_keys(self.shift, self.ctrl), self.place_turn);
                                // (Turned before it is put down: R.)
                                let prop = scene.db.prop(def);
                                let facing = facing.or_else(|| prop.filter(|q| q.turns() && self.place_turn > 0).map(|_| rustpg_engine::decor::turn_facing(self.place_turn)));
                                let place_angle = if prop.is_some_and(|q| q.turns_freely()) { self.place_angle as f32 } else { 0.0 };
                                let facing = if place_angle != 0.0 { facing.or(Some(rustpg_engine::entity::Facing::Down)) } else { facing };
                                // (A prop turned is in the scene, at its real angle: `placing_ghosts`.)
                                if facing.is_none() || prop.is_none() {
                                    scene.standing(feet, || scene.draw_def(ek, def, feet, ghost));
                                }
                                draw_circle_lines(feet.x, feet.y, 3.0 * px, 1.5 * px, YELLOW);
                            }
                        }
                        None => draw_rectangle_lines(fx, fy, ts, ts, px, Color::new(1.0, 1.0, 1.0, 0.25)),
                    }
                }
                (_, Tool::Build) => {
                    let col = Color::new(1.0, 0.85, 0.2, 0.9);
                    let b = &self.build;
                    let wall = scene.db.prop(&b.wall).filter(|d| build::is_wall(d));
                    match (&self.drag, b.mode) {
                        // The rectangle a room, a house or a roof will stand on.
                        (Some(Drag::BuildRect { from }), mode) => {
                            let r = build::drag_rect(*from, w, ts);
                            if b.round && matches!(mode, BuildMode::Room | BuildMode::House) {
                                // (The rectangle faintly, the round room or house in it.)
                                let c = r.center();
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, px, Color::new(1.0, 0.85, 0.2, 0.5));
                                draw_ellipse(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, Color::new(1.0, 0.85, 0.2, 0.15));
                                draw_ellipse_lines(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, 3.0 * px, col);
                            } else {
                                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 0.85, 0.2, 0.15));
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0 * px, col);
                            }
                        }
                        // A straight wall (Shift) from where the drag began.
                        (Some(Drag::Wall { last: None, from, .. }), _) => {
                            let a = vec2(build::edge(from.x, ts), build::edge(from.y, ts));
                            let e = if (w.x - from.x).abs() >= (w.y - from.y).abs() { vec2(build::edge(w.x, ts), a.y) } else { vec2(a.x, build::edge(w.y, ts)) };
                            draw_line(a.x, a.y, e.x, e.y, 4.0 * px, col);
                        }
                        (_, BuildMode::Roof) if b.roof_draw != RoofDraw::Rectangle => draw_rectangle_lines(fx, fy, ts, ts, 2.0 * px, col),
                        // The stair's tile (going up, the two it rises over north of it).
                        (_, BuildMode::Level) => {
                            draw_rectangle_lines(fx, fy, ts, ts, 3.0 * px, col);
                            if b.level_up {
                                draw_rectangle_lines(fx, fy - 2.0 * ts, ts, 2.0 * ts, 1.5 * px, Color::new(1.0, 0.85, 0.2, 0.5));
                            }
                        }
                        (_, BuildMode::Doors) => {
                            // What a click would change.
                            if let Some(hit) = ws.build_pick(w, |d| build::is_wall(d) || build::is_house(d)) {
                                if hit.prop.building.as_ref().is_some_and(|b| b.round) {
                                    let c = hit.rect.center();
                                    draw_ellipse_lines(c.x, c.y, hit.rect.w / 2.0, hit.rect.h / 2.0, 0.0, 3.0 * px, col);
                                } else {
                                    draw_rectangle_lines(hit.rect.x, hit.rect.y, hit.rect.w, hit.rect.h, 3.0 * px, col);
                                }
                            }
                        }
                        (_, BuildMode::Walls) => match wall {
                            // Where the wall starts: a thick one's tile, a thin one's corner.
                            Some(def) if !build::thin(def) => {
                                let c = build::point_px(def, build::wall_point(def, w, ts), ts);
                                draw_rectangle_lines(c.x - ts / 2.0, c.y - ts / 2.0, ts, ts, 2.0 * px, col);
                            }
                            _ => draw_circle(build::edge(w.x, ts), build::edge(w.y, ts), 4.0 * px, col),
                        },
                        _ => draw_circle(build::edge(w.x, ts), build::edge(w.y, ts), 4.0 * px, col),
                    }
                }
                (_, Tool::Terrain) => {
                    let erase = self.shift || self.material.as_deref() == Some("");
                    let col = if erase { RED } else { Color::new(0.4, 1.0, 0.5, 1.0) };
                    let fill = Color::new(col.r, col.g, col.b, 0.25);
                    let (r, brush) = (self.brush.size, self.brush);
                    let square = |a: Vec2, b: Vec2| {
                        let (lo, hi) = (a.min(b), a.max(b));
                        draw_rectangle(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, fill);
                        draw_rectangle_lines(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, 1.5 * px, col);
                    };
                    let round = Brush { snap: brush.snap || self.ctrl, ..brush };
                    match (&self.drag, self.ground_mode) {
                        (Some(Drag::GroundShape { from, .. }), GroundMode::Rect) => square(brush.corner(*from), brush.corner(w)),
                        (Some(Drag::GroundShape { from, .. }), m) if m.round() => {
                            let (c, r) = round.ellipse(*from, w, m == GroundMode::Circle);
                            if self.ground_ring {
                                let (o, i) = (r + Vec2::splat(brush.size), (r - Vec2::splat(brush.size)).max(Vec2::ZERO));
                                draw_ellipse_lines(c.x, c.y, o.x, o.y, 0.0, 1.5 * px, col);
                                draw_ellipse_lines(c.x, c.y, i.x, i.y, 0.0, 1.5 * px, col);
                                draw_ellipse_lines(c.x, c.y, r.x, r.y, 0.0, (brush.size * 2.0).max(px), Color::new(col.r, col.g, col.b, 0.3));
                            } else {
                                draw_ellipse(c.x, c.y, r.x, r.y, 0.0, fill);
                                draw_ellipse_lines(c.x, c.y, r.x, r.y, 0.0, 1.5 * px, col);
                            }
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, m) if m.round() => {
                            let c = round.middle(w);
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, GroundMode::Water) => self.draw_water_ways(map, w, px),
                        (_, GroundMode::Smooth) => {
                            let blue = Color::new(0.5, 0.8, 1.0, 1.0);
                            draw_circle(w.x, w.y, r, Color::new(blue.r, blue.g, blue.b, 0.15));
                            draw_circle_lines(w.x, w.y, r, 1.5 * px, blue);
                        }
                        (Some(Drag::GroundShape { from, .. }), _) => {
                            let (a, b) = (brush.line_end(*from), brush.line_end(w));
                            draw_line(a.x, a.y, b.x, b.y, (r * 2.0).max(px), Color::new(col.r, col.g, col.b, 0.35));
                            draw_circle_lines(a.x, a.y, r, 1.5 * px, col);
                            draw_circle_lines(b.x, b.y, r, 1.5 * px, col);
                        }
                        (_, GroundMode::Rect) => {
                            let c = brush.corner(w);
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, GroundMode::Fill) => {
                            let c = rustpg_engine::ground::CELL as f32;
                            draw_rectangle_lines((w.x / c).floor() * c, (w.y / c).floor() * c, c, c, 2.0 * px, col);
                        }
                        (_, GroundMode::Line) => {
                            let a = brush.line_end(w);
                            draw_circle_lines(a.x, a.y, r, 1.5 * px, col);
                        }
                        _ if brush.square => {
                            let (a, b) = brush.square_at(w);
                            square(a, b);
                        }
                        _ => draw_circle_lines(w.x, w.y, r, 1.5 * px, col),
                    }
                }
                (None, Tool::Select) => {
                    // What a click would select.
                    let at = look.to_screen(w);
                    match self.things_at(ws, map, at).first() {
                        // (What stands is outlined by the scene: `Self::outlined`; what lies flat is framed.)
                        Some(Selection::Entity(uid)) if !self.sel.contains(&Selection::Entity(*uid)) => {
                            if let Some(e) = map.entity(*uid).filter(|e| lies_flat(scene, e)) {
                                let r = scene.entity_rect(e);
                                scene.standing(vec2(e.x, e.y), || draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, HOVERED));
                            }
                        }
                        Some(Selection::Scenery(d)) if !self.sel.contains(&Selection::Scenery(*d)) => {
                            let (r, flat) = scene.decor_rect(map, d);
                            if flat {
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, HOVERED);
                            }
                        }
                        Some(Selection::Zone(uid)) if !self.sel.contains(&Selection::Zone(*uid)) => {
                            if let Some(z) = map.zones.iter().find(|z| z.uid == *uid) {
                                draw_zone(z, ts, None, 1.5 * px, Color::new(1.0, 1.0, 1.0, 0.8));
                            }
                        }
                        Some(_) => {}
                        None => draw_rectangle_lines(fx, fy, ts, ts, px, Color::new(1.0, 1.0, 1.0, 0.25)),
                    }
                }
                (None, Tool::Zones | Tool::Collision) => draw_rectangle_lines(fx, fy, ts, ts, 1.5 * px, Color::new(1.0, 1.0, 1.0, 0.6)),
                _ => {}
            }
        }
        draw_rectangle_lines(0.0, 0.0, mw, mh, 2.0 * px, Color::new(1.0, 1.0, 1.0, 0.5));
        set_default_camera();
    }

    /// What egui writes and draws over the picture: names, the selection box, the handles.
    fn labels(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let Some(doc) = doc_of(p.ws, name) else { return };
        let (ts, look) = (p.ws.ts(), self.look());
        let painter = ui.painter_at(self.rect);
        let canvas = self.rect;
        let font = egui::FontId::proportional(12.0);
        let tag = |at: egui::Pos2, text: &str, color: egui::Color32, back: egui::Color32| {
            let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
            let mut r = egui::Rect::from_center_size(at, galley.size() + egui::vec2(8.0, 3.0));
            // (A label that would show in part shows whole inside the canvas: near its edge it
            // was cut off, "to_village > village:house_door" read "e:house_door".)
            if canvas.intersects(r) {
                r = r.translate(inside(r, canvas.shrink(2.0)));
            }
            painter.rect_filled(r, 3.0, back);
            painter.galley(r.min + egui::vec2(4.0, 1.5), galley, color);
        };
        let back = egui::Color32::from_black_alpha(150);
        let hidden = p.ws.view_marks(name, false);
        if self.opts.zones {
            for z in doc.map.zones.iter().filter(|z| !hidden.zones.contains(&z.uid)) {
                let selected = self.sel.contains(&Selection::Zone(z.uid));
                let r = z.pixel_rect(ts);
                if r.w * look.zoom > 26.0 || selected {
                    let c = zone_color(&z.kind);
                    tag(self.to_points(look.to_screen(r.center())), &zone_label(z), if selected { egui::Color32::YELLOW } else { c32(Color::new(c.r * 0.5 + 0.5, c.g * 0.5 + 0.5, c.b * 0.5 + 0.5, 1.0)) }, back);
                }
            }
        }
        if look.zoom >= 1.2 {
            let view = look.visible();
            for e in doc.map.entities.iter().filter(|e| !e.name.is_empty() && view.contains(vec2(e.x, e.y)) && self.layers[2] && !hidden.entities.contains(&e.uid)) {
                tag(self.to_points(look.to_screen(vec2(e.x, e.y))) + egui::vec2(0.0, 9.0), &e.name, egui::Color32::from_rgb(255, 255, 160), egui::Color32::from_black_alpha(110));
            }
        }
        if let [Selection::Entity(uid)] = self.sel.as_slice() {
            if let Some(e) = doc.map.entity(*uid) {
                let mid = |x: i32, y: i32| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
                for (k, pt) in e.patrol.iter().flat_map(|r| r.points.iter().enumerate()) {
                    tag(self.to_points(look.to_screen(mid(pt.0, pt.1))) - egui::vec2(0.0, 12.0), &(k + 1).to_string(), egui::Color32::from_rgb(120, 240, 255), back);
                }
                for s in e.schedule.iter().filter(|s| s.map.is_empty() || s.map == doc.map.name) {
                    let text = if s.inside { format!("{} in", s.time_text()) } else { s.time_text() };
                    tag(self.to_points(look.to_screen(mid(s.x, s.y))) - egui::vec2(0.0, 12.0), &text, egui::Color32::from_rgb(255, 200, 110), back);
                }
            }
        }
        if let Some(scrub) = &self.scrub {
            for (who, t, _) in &scrub.actors {
                tag(self.to_points(look.to_screen(vec2((t.x + 0.5) * ts, (t.y + 0.5) * ts))) - egui::vec2(0.0, 16.0), who, egui::Color32::from_rgb(255, 150, 220), back);
            }
            // What the camera frames: the game's window (1280 x 720 at the normal view size)
            // around its middle, as big here as this view shows the world.
            if let Some((c, zoom)) = scrub.camera {
                let game = render::iso::normal_scale(1280.0, 720.0) * render::iso::UPRIGHT * zoom.max(0.1);
                let size = egui::vec2(1280.0, 720.0) * (look.zoom / game) / self.ppp;
                let mid = self.to_points(look.to_screen(vec2((c.x + 0.5) * ts, (c.y + 0.5) * ts)));
                let frame = egui::Rect::from_center_size(mid, size);
                painter.rect_stroke(frame, 0.0, egui::Stroke::new(2.0, egui::Color32::from_rgb(100, 215, 255)), egui::StrokeKind::Inside);
                tag(frame.center_top() + egui::vec2(0.0, 10.0), "the camera", egui::Color32::from_rgb(100, 215, 255), back);
            }
        }
        for (_, h, _) in self.handles(p.ws, &doc.map) {
            let c = self.to_points(h);
            painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 2.0, egui::Color32::YELLOW);
            painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 2.0, egui::Stroke::new(1.0, egui::Color32::BLACK), egui::StrokeKind::Inside);
        }
        if let (Some(Drag::Box { from, .. }), Some(w)) = (&self.drag, self.hover) {
            let r = egui::Rect::from_two_pos(self.to_points(*from), self.to_points(look.to_screen(w)));
            painter.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(255, 220, 60, 28));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.5, egui::Color32::YELLOW), egui::StrokeKind::Inside);
        }
        // Where the pointer is, in tiles.
        if let Some(w) = self.hover {
            let tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
            if doc.map.in_bounds(tile.0, tile.1) {
                painter.text(self.rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, format!("{}, {}", tile.0, tile.1), font.clone(), egui::Color32::from_white_alpha(200));
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        view: MapView,
        thumbs: Thumbs,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
        asks: Vec<String>,
        link: Option<(String, String)>,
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

    /// The tab of the village of a scratch copy of the example, without a graphics adapter (the
    /// map itself isn't drawn; its panels and its input work).
    fn village(test: &str) -> Harness<'static, State> {
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.refresh_refs();
        ws.history_frame(None);
        ws.open_map("village");
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let state = State { ws, view: MapView::default(), thumbs: Thumbs::default(), lists, asks: Vec::new(), link: None, dir };
        Harness::builder().with_size(egui::vec2(1300.0, 1400.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
                s.view.show(ui, &mut parts, "village");
                for ask in parts.asks {
                    s.asks.push(match ask {
                        Ask::OpenDef(k, id) => format!("open {} {id}", k.name()),
                        Ask::OpenMap(m) => format!("map {m}"),
                        Ask::Graph => "graph".into(),
                        Ask::TestSetup => "test setup".into(),
                        Ask::New(k) => format!("new {}", k.name()),
                        Ask::PlayHere(t, setup) => format!("play {},{}{}", t.0, t.1, if setup { " setup" } else { "" }),
                        Ask::Usages(k, id) => format!("usages {} {id}", k.name()),
                        Ask::Try(t, on, _, at, _) => format!("try {},{} {on:?} {at:?}", t.0, t.1),
                    });
                }
            },
            state,
        )
    }

    /// A placed chest given a container of its own: it starts as its definition's (the slots,
    /// the state it opens to), not as an empty one that would no longer open its lid.
    #[test]
    fn a_placed_things_own_starts_as_its_definitions() {
        let mut h = village("own");
        h.run();
        h.state_mut().ws.run_line("map.place prop chest 30 40").unwrap();
        h.state_mut().ws.history_frame(None);
        let (uid, theirs) = {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            let uid = map.entities.iter().filter(|e| e.def == "chest").map(|e| e.uid).max().expect("the chest placed");
            (uid, s.ws.project.db.prop("chest").and_then(|d| d.container.clone()).filter(|c| !c.open_state.is_empty()).expect("the example's chest opens to a state"))
        };
        h.state_mut().view.sel = vec![Selection::Entity(uid)];
        h.run();
        h.get_by_label("Add Container").click();
        h.run();
        h.run();
        let own = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().container.clone().expect("its own container");
        assert_eq!((own.size, own.open_state.as_str()), (theirs.size, theirs.open_state.as_str()));
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    /// A transition drawn on another map waits for its other side: this map's Zones tool is
    /// readied for it once (Transition picked), and another tool picked after stays.
    /// The script's `mapzone` takes the panel's names, also those of two words (E2 of the
    /// editor's complete test).
    #[test]
    fn a_kind_of_zone_is_named_as_the_panel_names_it() {
        assert_eq!(["Trigger", "Fishing spot", "world exit", "FishingSpot", "Nothing such"].map(zone_kind_named), ["Trigger", "FishingSpot", "WorldExit", "FishingSpot", "Nothing such"]);
    }

    #[test]
    fn a_waiting_transition_readies_the_zones_tool_of_another_map() {
        let mut h = village("link");
        h.run();
        assert_eq!(h.state().view.tool, Tool::Select);
        h.state_mut().link = Some(("forest".into(), "transition_9".into()));
        h.run();
        assert_eq!((h.state().view.tool, h.state().view.zone_kind.as_str()), (Tool::Zones, "Transition"));
        h.get_by_label("forest: transition_9 waits for its other side");
        h.state_mut().view.tool = Tool::Select;
        h.run();
        assert_eq!(h.state().view.tool, Tool::Select, "readied once, not held");
        let _ = std::fs::remove_dir_all(&h.state().dir);
        // Its own map's tool is left alone.
        let mut h = village("link-own");
        let blank = ZoneKind::Transition { target_map: String::new(), target_zone: String::new() };
        let uid = h.state_mut().ws.add_zone(blank, (3, 3, 2, 1)).unwrap();
        let zone = h.state().ws.describe_object(Selection::Zone(uid));
        h.state_mut().link = Some(("village".into(), zone.clone()));
        h.run_steps(8);
        assert_eq!(h.state().view.tool, Tool::Select);
        let said = format!("village: {zone} waits for its other side");
        h.get_by_label(&said);
        // That side undone, nothing waits any more (the next transition drawn is a first side again).
        h.state_mut().ws.undo().unwrap();
        h.run_steps(8);
        assert!(h.state().link.is_none());
        assert!(h.query_by_label(&said).is_none());
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    #[test]
    fn a_structure_is_worked_on_as_a_map_with_its_facts_in_the_inspector() {
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-structure", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.refresh_refs();
        ws.history_frame(None);
        let def = ws.project.db.structure("garden").expect("the example has a garden").clone();
        let name = ws.open_structure("garden").unwrap();
        ws.open_map(&name);
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let state = State { ws, view: MapView::default(), thumbs: Thumbs::default(), lists, asks: Vec::new(), link: None, dir };
        let mut h = Harness::builder().with_size(egui::vec2(1300.0, 1000.0)).build_ui_state(
            move |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
                s.view.show(ui, &mut parts, &name);
            },
            state,
        );
        h.run();
        // Nothing selected: the structure's own facts, not a map's light and weather.
        assert!(h.query_all_by_label_contains("A structure · 6 x 5 tiles").next().is_some());
        assert!(h.query_all_by_label("Light and weather").next().is_none());
        let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        field.focus();
        field.type_text(" (old)");
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.project.db.structure("garden").unwrap().name, format!("{} (old)", def.name));
        assert_eq!(s.ws.timeline.done.len(), 1, "typed, it is one step");
        // What it holds is listed as on any map; a piece of it taken away is gone from the
        // definition too, as a step of its own.
        let pieces = def.decor.len();
        let on_map = s.ws.doc.as_ref().unwrap().map.decor.len();
        assert_eq!(on_map, pieces, "the fence that hangs a pixel over its edge is on its map too");
        // A structure holds no zones: the tool for them isn't offered there.
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Zones").next().is_none());
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Collision").next().is_some());
        let first = s.ws.doc.as_ref().unwrap().map.decor[0];
        h.state_mut().view.sel = vec![Selection::Scenery(first)];
        h.run();
        h.get_by_label("Delete").click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.decor.len(), on_map - 1);
        assert_eq!(s.ws.project.db.structure("garden").unwrap().decor.len(), pieces - 1);
        assert_eq!(s.ws.timeline.done.len(), 2);
        // Undone, it stands on the map again.
        h.state_mut().ws.undo().unwrap();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.decor.len(), on_map);
        assert_eq!(s.ws.project.db.structure("garden").unwrap().decor.len(), pieces);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_outliner_selects_and_the_inspector_changes_and_deletes() {
        let mut h = village("inspector");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "elder").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "elder").click();
        h.run();
        assert_eq!(h.state().view.sel, [Selection::Entity(uid)]);
        // Its form: what means something for a character, not a prop's fields.
        for label in ["Section Placed here", "Section Daily life", "Name", "Facing", "Schedule"] {
            assert!(h.query_all_by_label(label).next().is_some(), "no \"{label}\"");
        }
        assert!(h.query_all_by_label("Container").next().is_none() && h.query_all_by_label("Lock").next().is_none());
        // Typing a name changes the placed character, as one step with its name.
        let name = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        name.focus();
        name.type_text("_1");
        h.run();
        let now = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().name.clone();
        assert!(now.contains("_1") && now != "elder", "{now}");
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "elder: Name", "named as a definition's form names its steps");
        // The definition is one click away.
        h.get_by_label("Edit definition").click();
        h.run();
        assert_eq!(h.state().asks, ["open character elder"]);
        // Delete, and undo brings the character back as it was.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Delete").click();
        h.run();
        assert!(h.state().ws.doc.as_ref().unwrap().map.entity(uid).is_none() && h.state().view.sel.is_empty());
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().name, "elder");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_placed_character_moves_its_own_way_or_its_definitions() {
        let mut h = village("behaviour");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "rufus").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "rufus").click();
        h.run();
        // None of its own: the line under it says what its definition does.
        let note = "None: as its definition, it wanders up to 4 tiles from its place";
        assert!(h.query_all_by_label(note).next().is_some(), "no note under Behavior");
        h.get_by_label("Add Behavior").click();
        h.run();
        let e = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().clone();
        assert_eq!(e.behavior, Some(rustpg_engine::defs::Behavior::Static), "its own: it stands still");
        assert!(h.query_all_by_label(note).next().is_none(), "the note is for none");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_tools_offer_what_they_place() {
        let mut h = village("tools");
        h.run();
        // Zones: every kind the engine has, by name.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Zones").click();
        h.run();
        for kind in ["Spawn", "Portal", "Trigger", "Spawner", "Transition", "Fishing spot", "Ambience", "Encounter", "Drop", "Trap"] {
            assert!(h.query_all_by_label(kind).next().is_some(), "no zone kind \"{kind}\"");
        }
        h.get_by_label("Encounter").click();
        h.run();
        assert_eq!(h.state().view.zone_kind, "Encounter");
        // (A round zone: the shape above the kinds.)
        assert!(!h.state().view.zone_round);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Round").click();
        h.run();
        assert!(h.state().view.zone_round);
        // Place: the list is searched, and a click arms what the map's clicks put down.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Place").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search what to place");
        search.focus();
        search.type_text("town guard");
        h.run();
        assert!(h.query_all_by_label("Villager").next().is_none(), "the list is searched");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Town Guard").click();
        h.run();
        assert_eq!(h.state().view.place, Some((RefKind::Character, "guard".to_string())));
        // Terrain: the materials, and a pick.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain").click();
        h.run();
        assert!(h.query_all_by_label("Erase (no ground)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Cobblestone").click();
        h.run();
        assert_eq!(h.state().view.material.as_deref(), Some("cobblestone"));
        // The round shapes: Circle as a ring, then Smooth.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Circle").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Ring").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Circle);
        assert!(h.state().view.ground_ring);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Smooth").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Smooth);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Terrain tool's *Water's way*: no material list, a body of water picked, then its way set
    /// by the panel's buttons (downstream south, then still, then its own way again).
    #[test]
    fn the_water_s_way_is_set_by_the_terrain_tool() {
        use rustpg_engine::map::WaterFlow;
        let mut h = village("water-way");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Water's way").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Water);
        assert!(h.query_all_by_label("Erase (no ground)").next().is_none(), "no materials: a way needs none");
        assert!(h.query_all_by_label("Click a body of water on the map.").next().is_some());
        // A point in the village's water (its first water cell in the map's order).
        let at = {
            let ws = &h.state().ws;
            let map = &ws.doc.as_ref().unwrap().map;
            let (w, hh) = map.ground.size();
            let water = |v: u8| map.material_of(v).and_then(|id| ws.project.db.material(id)).is_some_and(|d| d.water.is_some());
            let c = rustpg_engine::ground::CELL as f32;
            (0..hh as i32).flat_map(|y| (0..w as i32).map(move |x| (x, y))).find(|&(x, y)| water(map.ground.get(x, y))).map(|(x, y)| vec2((x as f32 + 0.5) * c, (y as f32 + 0.5) * c)).expect("the village has water")
        };
        h.state_mut().view.water_at = Some(at);
        h.run();
        h.get_by_label("Runs south").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(Some(WaterFlow::Toward(180.0))));
        assert!(h.query_all_by_label("This water runs toward 180 degrees (south)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Still").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(Some(WaterFlow::Still)));
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Its own way").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(None));
        assert!(h.state().ws.status.0.contains("finds its own way"), "{}", h.state().ws.status.0);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_build_tool_offers_walls_looks_and_doors_and_builds_a_marked_roof() {
        let mut h = village("build");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Build").click();
        h.run();
        // It starts with the first wall, building, door and window there are, so a drag builds.
        let b = &h.state().view.build;
        assert_eq!((b.mode, b.wall.as_str()), (BuildMode::Walls, "stone_wall"));
        assert!(!b.style.is_empty() && !b.door.is_empty() && !b.window.is_empty());
        // Walls: the wall props (not the pieces a set turns for its sides); a click picks one.
        assert!(h.query_all_by_label("Plaster panel (thin)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Timber frame").click();
        h.run();
        assert_eq!(h.state().view.build.wall, "timber_frame");
        // House: the buildings to build like.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "House").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Stone house").click();
        h.run();
        assert_eq!(h.state().view.build.style, "house_stone");
        // Doors: what a click puts in.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Doors").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "A window").click();
        h.run();
        assert_eq!(h.state().view.build.put, build::Put::Window);
        // Roof: tiles marked by hand get their roof with Build roof, one step with its props.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Roof").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Paint tiles").click();
        h.run();
        assert!(h.query_all_by_label("0 tiles marked").next().is_some());
        let (decor, props) = (h.state().ws.doc.as_ref().unwrap().map.decor.len(), h.state().ws.project.db.props.len());
        h.state_mut().view.build.cells = [(40, 30), (41, 30), (41, 31)].into();
        h.run();
        assert!(h.query_all_by_label("3 tiles marked").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Build roof").click();
        h.run();
        h.run();
        let s = h.state();
        assert!(s.view.build.cells.is_empty());
        assert_eq!((s.ws.doc.as_ref().unwrap().map.decor.len(), s.ws.project.db.props.len()), (decor + 2, props + 2));
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Build a roof over 3 tiles");
        assert!(s.ws.project.db.props.last().unwrap().id.starts_with("house_stone_roof_"));
        // One undo takes the roof and its props away.
        h.state_mut().ws.undo().unwrap();
        let s = h.state();
        assert_eq!((s.ws.doc.as_ref().unwrap().map.decor.len(), s.ws.project.db.props.len()), (decor, props));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parallax_layers_are_switched_in_the_layers_menu() {
        let mut h = village("parallax");
        h.run();
        assert!(h.state().view.opts.parallax, "drawn as the game draws them at first");
        assert!(h.state().view.status(&h.state().ws, "village").contains(" parallax=on:"));
        h.get_by_label("Layers").click();
        h.run();
        h.get_by_label("Parallax layers").click();
        h.run();
        assert!(!h.state().view.opts.parallax);
        assert!(h.state().view.status(&h.state().ws, "village").contains(" parallax=off:1"), "the village has a layer of clouds");
        if h.query_all_by_label("Parallax layers").next().is_none() {
            // (The menu closed with the click: opened again.)
            h.get_by_label("Layers").click();
            h.run();
        }
        h.get_by_label("Parallax layers").click();
        h.run();
        assert!(h.state().view.opts.parallax);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn several_things_are_put_in_a_row_copied_and_replaced() {
        let mut h = village("many");
        h.run();
        let uid = |h: &Harness<'static, State>, name: &str| h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == name).unwrap().uid;
        let (elder, mira) = (uid(&h, "elder"), uid(&h, "mira"));
        h.get_by_role_and_label(egui::accesskit::Role::Button, "elder").click();
        h.run();
        h.state_mut().view.sel.push(Selection::Entity(mira));
        h.run();
        // Two selected: in a row with the first.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "In a row").click();
        h.run();
        let y = |h: &Harness<'static, State>, uid: u32| h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().y;
        assert_eq!(y(&h, elder), y(&h, mira));
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Put in a row");
        // Copied and pasted: two more, selected, with names of their own.
        let entities = h.state().ws.doc.as_ref().unwrap().map.entities.len();
        {
            let s = h.state_mut();
            let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
            s.view.act(&mut parts, "village", "copy");
            s.view.act(&mut parts, "village", "paste");
        }
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.entities.len(), entities + 2);
        assert_eq!(s.view.sel.len(), 2);
        assert!(!s.view.sel.contains(&Selection::Entity(elder)));
        // One clipboard: what the view copied the command pastes too, and what the command made
        // is the view's selection then.
        let before = s.view.sel.clone();
        h.state_mut().ws.run_line("map.paste 20 20").unwrap();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.entities.len(), entities + 4);
        assert_eq!(s.view.sel.len(), 2);
        assert!(s.view.sel.iter().all(|x| !before.contains(x)), "{:?}", s.view.sel);
        h.state_mut().ws.undo();
        h.state_mut().view.sel = before;
        h.run();
        // One of them replaced by a guard, picked from the searched list.
        h.state_mut().view.sel.truncate(1);
        h.run();
        let Selection::Entity(copy) = h.state().view.sel[0] else { panic!() };
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Replace with…").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search what to replace with");
        search.focus();
        search.type_text("town guard");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Town Guard").click();
        h.run();
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entity(copy).unwrap().def, "guard");
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Replace with Town Guard");
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entities.len(), entities);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_inspectors_steps_are_named_by_what_changed() {
        let mut h = village("step-names");
        h.run();
        let last = |h: &Harness<'static, State>| h.state().ws.timeline.done.last().map(|c| c.label.clone()).unwrap_or_default();
        // The map's settings (nothing selected): the map's name and the field.
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Fog").click();
        h.run();
        h.run();
        assert_eq!(last(&h), "village: Fog");
        // A zone: "Zone", its name, the field.
        let zone = h.state().ws.doc.as_ref().unwrap().map.zones[0].clone();
        h.state_mut().view.sel = vec![Selection::Zone(zone.uid)];
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Width").set_value_accesskit((zone.w + 1) as f64);
        h.run();
        h.run();
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.zones[0].w, zone.w + 1);
        assert_eq!(last(&h), format!("Zone {}: Width", zone.name));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_event_added_in_the_inspector_is_a_step_of_the_map() {
        let mut h = village("events");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().uid;
        let triggers = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().triggers.clone();
        let before = triggers(&h);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        // The event sheet in the Inspector (scrolled to: it is below the character's day): a
        // new event from the list of what a placed thing gets.
        h.get_by_label("+ Add an event…").scroll_to_me();
        h.run();
        h.get_by_label("+ Add an event…").click();
        h.run();
        h.get_by_label("When it is defeated").click();
        h.run();
        let now = triggers(&h);
        assert_eq!(now.len(), before.len() + 1);
        assert_eq!(now.last().unwrap().on, rustpg_engine::events::TriggerOn::Defeat);
        // (Named in the sheet's own words, not by the field the list is in.)
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "guard: an event added (When it is defeated)");
        // An action from the palette; undone twice, the guard is as it was.
        // (Its own event is open too: the new one's list is the last.)
        h.query_all_by_label("+ Add an action…").last().unwrap().scroll_to_me();
        h.run();
        h.query_all_by_label("+ Add an action…").last().unwrap().click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the actions");
        search.focus();
        search.type_text("experience");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Give experience").click();
        h.run();
        assert!(matches!(triggers(&h).last().unwrap().actions.as_slice(), [rustpg_engine::events::Action::GiveXp { .. }]));
        // (Within a second of the event, the action is part of the same step: the Inspector's
        // changes of one thing come together as typing does.)
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(triggers(&h), before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_event_of_a_placed_thing_is_tried_from_beside_it() {
        let mut h = village("try");
        h.run();
        let guard = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().clone();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        h.get_by_label("Try it").scroll_to_me();
        h.run();
        h.get_by_label("Try it").click();
        h.run();
        // Asked for: the game with the hero on a tile beside the guard, his event raised.
        let ts = h.state().ws.ts();
        let at = ((guard.x / ts).floor() as i32, ((guard.y - 0.5) / ts).floor() as i32);
        let [ask] = h.state().asks.as_slice() else { panic!("{:?}", h.state().asks) };
        // (The event the button is on alone: the guard's first own event.)
        let near = [(0, 1), (-1, 0), (1, 0), (0, -1), (0, 2)].iter().any(|d| *ask == format!("try {},{} Interact Some(Own(0))", at.0 + d.0, at.1 + d.1));
        assert!(near, "{ask} (the guard stands on {at:?})");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_placed_things_definition_events_are_shown_under_its_own_and_tried_alone() {
        let mut h = village("definition-events");
        h.run();
        let guard = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().clone();
        // Its definition gets an event of its own (what every guard does when talked to).
        let event: rustpg_engine::events::Trigger = serde_json::from_value(serde_json::json!({"on": "Interact", "actions": [{"SetFlag": {"name": "def_try", "value": true}}]})).unwrap();
        let (def_name, k) = {
            let db = &mut h.state_mut().ws.project.db;
            let def = db.characters.iter_mut().find(|c| c.id == guard.def).unwrap();
            def.triggers.push(event);
            (def.name.clone(), def.triggers.len() - 1)
        };
        let own = guard.triggers.len();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        // Under its own events: the definition's, named, read only, with a way to change them.
        let heading = format!("From its definition ({def_name})");
        h.get_by_label(&heading).scroll_to_me();
        h.run();
        h.get_by_label(&format!("Change them in {def_name}")).click();
        h.run();
        assert_eq!(h.state().asks, [format!("open character {}", guard.def)]);
        h.state_mut().asks.clear();
        // *Try it* in reading order: the placed ones, then the definition's.
        let tries = h.query_all_by_label("Try it").count();
        assert_eq!(tries, own + k + 1, "{own} own, {} of its definition", k + 1);
        h.query_all_by_label("Try it").last().unwrap().scroll_to_me();
        h.run();
        h.query_all_by_label("Try it").last().unwrap().click();
        h.run();
        let [ask] = h.state().asks.as_slice() else { panic!("{:?}", h.state().asks) };
        assert!(ask.ends_with(&format!("Interact Some(Definition({k}))")), "{ask}");
        // Folded, it opens to its sentences (the definition's own words, not fields).
        assert_eq!(h.query_all_by_label_contains("def_try").count(), 0, "folded at first");
        h.get_by_label_contains(&format!("Open its definition's event {}: When", k + 1)).click();
        h.run();
        assert!(h.query_all_by_label_contains("def_try").count() > 0);
        // A definition without events shows nothing of it.
        h.state_mut().ws.project.db.characters.iter_mut().find(|c| c.id == guard.def).unwrap().triggers.clear();
        h.run();
        assert!(h.query_by_label(&heading).is_none());
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scenery_is_listed_by_what_it_is_and_made_interactive() {
        let mut h = village("scenery");
        h.run();
        // The Outliner's Scenery group (found by the search) selects every piece of a prop.
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search this map");
        search.focus();
        search.type_text("young oak");
        h.run();
        let oaks = h.state().ws.doc.as_ref().unwrap().map.decor.iter().filter(|d| h.state().ws.doc.as_ref().unwrap().map.decor_defs[d.def as usize] == "oak_tree").count();
        assert!(oaks > 1);
        h.get_by_label(&format!("Young Oak x {oaks}")).click();
        h.run();
        assert_eq!(h.state().view.sel.len(), oaks);
        assert!(h.query_all_by_label(&format!("{oaks} things selected")).next().is_some());
        // What is selected, with the ground under it, becomes a structure named by what is typed.
        let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "The structure's name");
        field.focus();
        field.type_text("Oak grove");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Save as structure").click();
        h.run();
        let grove = h.state().ws.project.db.structure("oak_grove").expect("the structure is made").clone();
        assert!(grove.decor.len() >= oaks && grove.w > 1 && grove.h > 1, "{} decorations on {}x{}", grove.decor.len(), grove.w, grove.h);
        assert_eq!(h.state().asks, ["open structure oak_grove"]);
        assert!(h.state_mut().ws.undo().is_some_and(|m| m.contains("Save Oak grove as a structure")));
        assert!(h.state().ws.project.db.structure("oak_grove").is_none());
        // One piece: its own small form, and the way to an object of the map and back.
        let one = h.state().view.sel[0];
        h.state_mut().view.sel = vec![one];
        h.run();
        let (entities, decor) = (h.state().ws.doc.as_ref().unwrap().map.entities.len(), h.state().ws.doc.as_ref().unwrap().map.decor.len());
        h.get_by_label("Make interactive").click();
        h.run();
        let map = &h.state().ws.doc.as_ref().unwrap().map;
        assert_eq!((map.entities.len(), map.decor.len()), (entities + 1, decor - 1));
        assert!(matches!(h.state().view.sel.as_slice(), [Selection::Entity(_)]));
        assert!(h.query_all_by_label("Section Placed here").next().is_some(), "an object has the full form");
        h.get_by_label("Make scenery").click();
        h.run();
        let map = &h.state().ws.doc.as_ref().unwrap().map;
        assert_eq!((map.entities.len(), map.decor.len()), (entities, decor));
        assert_eq!(h.state().ws.timeline.done.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Make Young Oak interactive", "Make Young Oak scenery"]);
        h.state_mut().asks.clear();
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The canvas as a picture compared with a kept one: the example's house drawn by the map
    /// view's own drawing (`scene.rs` through `MapView::draw`, as agents get it), with its grid,
    /// zones and blocked tiles. Needs a graphics adapter: skipped without one, unless
    /// `RUSTPG_GPU_TESTS=1` asks for it (CI runs it on Vulkan's software renderer).
    /// `RUSTPG_BLESS=1` writes the kept picture anew (`crate::golden`).
    #[test]
    fn the_canvas_draws_the_house_as_the_kept_picture() {
        let required = crate::golden::gpu_required();
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-canvas", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::Yes).unwrap();
        ws.open_map("house");
        let (w, h) = ws.doc.as_ref().map(|d| (d.map.width, d.map.height)).unwrap();
        let spec = editor_core::mcp::exec::ShotSpec { rect: Some((0, 0, w, h)), zoom: Some(1.0), grid: Some(true), collision: Some(true), zones: Some(true), text: String::new() };
        let shot = MapView::shot(&mut ws, &spec).expect("the house is drawn");
        assert!(shot.w > 200 && shot.h > 100, "{}x{}", shot.w, shot.h);
        // (Graphics cards round edges differently, and the software renderer filters a little
        // differently: a little may be off; a broken drawing is not. Measured on 2026-12-03: the
        // card that wrote it byte for byte, lavapipe 0.035 %.)
        let kept = crate::golden::compare("map_house", &shot, crate::golden::Tolerance { channel: 24, percent: 0.5 });
        let _ = std::fs::remove_dir_all(dir);
        kept.unwrap();
    }

    /// A selected thing is outlined along its shape in the selection's colour (0.42; a box before),
    /// also turned: the house drawn with a prop that stands (not flat on the floor) turned by 30
    /// degrees and selected outlines it in [`SELECTED`] alone, and the picture gains the outline's
    /// gold where the picture without the selection has none. Needs a graphics adapter.
    #[test]
    fn a_selected_thing_is_outlined_along_its_shape() {
        let required = crate::golden::gpu_required();
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-outline", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::Yes).unwrap();
        ws.open_map("house");
        let db = ws.project.db.clone();
        let doc = ws.doc.as_mut().unwrap();
        let (w, h) = (doc.map.width, doc.map.height);
        // (A prop with a model that stands upright and turns freely: a chair, a table, a chest.)
        let e = doc
            .map
            .entities
            .iter_mut()
            .find(|e| e.kind == rustpg_engine::entity::EntityKind::Prop && db.prop(&e.def).is_some_and(|d| d.turns_freely() && !d.model.is_empty() && !d.flat))
            .expect("a prop that turns freely in the house");
        e.angle = 30;
        let (uid, def) = (e.uid, e.def.clone());
        let spec = editor_core::mcp::exec::ShotSpec { rect: Some((0, 0, w, h)), zoom: Some(1.0), grid: None, collision: None, zones: None, text: String::new() };
        let plain = MapView::shot(&mut ws, &spec).expect("the house is drawn");
        assert_eq!(rustpg_engine::render::scene3d::outlined_last(), None, "nothing selected: nothing outlined");
        let selected = MapView::shot_with(&mut ws, &spec, vec![Selection::Entity(uid)]).expect("the house is drawn");
        let (colours, rect) = rustpg_engine::render::scene3d::outlined_last().expect("the selection is outlined");
        assert_eq!(colours, vec![SELECTED], "the {def} in the selection's colour");
        assert!(rect.w > 4.0 && rect.h > 4.0 && rect.w < 400.0 && rect.h < 400.0, "the {def}'s part of the picture: {rect:?}");
        // The outline's gold, where the plain picture has none.
        let gold = |px: &[u8]| px[0] > 220 && (180..=235).contains(&px[1]) && px[2] < 110;
        let gained = selected.px.chunks(4).zip(plain.px.chunks(4)).filter(|(a, b)| gold(a) && !gold(b)).count();
        assert!(gained > 40, "the {def}'s outline: {gained} gold pixels more");
        if let Ok(out) = std::env::var("RUSTPG_OUTLINE_SHOT") {
            std::fs::write(out, selected.encode().unwrap()).unwrap();
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The editor loads a model when it is first shown: a project opened holds none, a map drawn
    /// those it shows (side by side before its first frame), another map adds its own; the art
    /// loaded again keeps them, reading again only a file that changed. Needs a graphics adapter.
    #[test]
    fn a_map_tab_loads_what_its_map_shows_and_a_reload_keeps_it() {
        use rustpg_engine::render::model::Need;
        let required = crate::golden::gpu_required();
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-needs", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::Yes).unwrap();
        assert!(ws.assets.models.loaded_needs().is_empty(), "nothing loaded for nothing");
        let shot = |ws: &mut Workspace, map: &str| {
            ws.open_map(map);
            let (w, h) = ws.doc.as_ref().map(|d| (d.map.width, d.map.height)).unwrap();
            MapView::shot(ws, &editor_core::mcp::exec::ShotSpec { rect: Some((0, 0, w, h)), zoom: Some(0.5), grid: None, collision: None, zones: None, text: String::new() }).unwrap();
            rustpg_engine::runtime::needs::map_needs(&ws.project.db, &ws.doc.as_ref().unwrap().map, true)
        };
        let house = shot(&mut ws, "house");
        let loaded = ws.assets.models.loaded_needs();
        assert!(ws.assets.models.all_loaded(&house) && !loaded.is_empty());
        assert!(loaded.iter().all(|n| house.contains(n)), "only what the house shows: {:?}", loaded.iter().filter(|n| !house.contains(n)).collect::<Vec<_>>());
        let village = shot(&mut ws, "village");
        let both = ws.assets.models.loaded_needs();
        assert!(both.len() > loaded.len() && both.iter().all(|n| house.contains(n) || village.contains(n)));
        // A model's file written anew (as an import does): read again; the rest kept as it was.
        let id = loaded.iter().find_map(|n| if let Need::Model(id) = n { Some(id.clone()) } else { None }).unwrap();
        let file = ws.project.db.model(&id).unwrap().file.clone();
        let other = ws.project.db.models.iter().find(|m| m.file != file && m.part.is_none() && m.clip_files.is_empty() && m.shared_clips.is_empty() && m.texture.is_empty()).unwrap().file.clone();
        let was = ws.assets.models.info(&id).unwrap().vertices;
        std::fs::copy(dir.join(&other), dir.join(&file)).unwrap();
        rustpg_engine::render::shared::forget(&dir.join(&file));
        ws.reload_assets();
        assert_eq!(ws.assets.models.loaded_needs(), both, "what was shown is still loaded");
        assert!(ws.assets.models.is_loaded(&id) && ws.assets.models.info(&id).unwrap().vertices != was, "{id} read again from {other}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A click on what hangs above everyone (a window's glow on Tilda's shop, as older projects
    /// placed them: put there for the test, the example's windows light themselves) picks it, not
    /// the house it hangs on; and a building is hit where it is drawn, not far above it (the
    /// thatched cottage south of the shop caught every click over the shop's front). Needs a
    /// graphics adapter (the buildings' models give their frames), as the test above.
    #[test]
    fn a_click_picks_what_is_drawn_there() {
        let required = crate::golden::gpu_required();
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-picks", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::Yes).unwrap();
        ws.open_map("village");
        let ts = ws.ts();
        let mut view = MapView::default();
        let mut map = ws.doc.as_ref().unwrap().map.clone();
        let slot = |map: &Map, id: &str| map.decor_defs.iter().position(|d| d == id).unwrap() as u16;
        let shop = *map.decor.iter().find(|d| d.def == slot(&map, "house_red_small")).unwrap();
        let shop_feet = vec2(shop.x as f32, shop.y as f32);
        // A glow hung by the shop's west window, and the thatched cottage nearest south of it.
        let glow = rustpg_engine::decor::Decor { def: map.decor_slot("window_glow"), x: shop.x - 48, y: shop.y - 32, flip: false, state: 0, layer: rustpg_engine::decor::DecorLayer::Above, angle: 0 };
        map.decor.push(glow);
        let slot = |id: &str| slot(&map, id);
        let cottage = *map.decor.iter().filter(|d| d.def == slot("cottage_thatched") && d.y > shop.y + 5 * ts as i32).min_by_key(|d| (d.x - shop.x).abs() + (d.y - shop.y).abs()).unwrap();
        view.cam = Some((shop_feet, 3.0));
        view.size = (1200, 800);
        let look = view.look();
        let pick = |at: Vec2| view.things_at(&ws, &map, at);        // The middle of the glow's picture: half its height above its feet.
        let glow_at = look.to_screen(vec2(glow.x as f32, glow.y as f32)) - vec2(0.0, 16.0 * look.iso().upright_scale());
        let here = pick(glow_at);
        assert_eq!(here.first(), Some(&Selection::Scenery(glow)), "{here:?}");
        // The shop's wall below the window: the shop, never the cottage four tiles south.
        let wall = look.to_screen(shop_feet - vec2(40.0, 4.0)) - vec2(0.0, 20.0 * look.iso().upright_scale());
        let there = pick(wall);
        assert!(there.contains(&Selection::Scenery(shop)), "{there:?}");
        assert!(!there.contains(&Selection::Scenery(cottage)), "the cottage at {},{} is hit over the shop: {there:?}", cottage.x, cottage.y);
        // The cottage itself still is, where it is drawn.
        let roof = look.to_screen(vec2(cottage.x as f32, cottage.y as f32) - vec2(0.0, 80.0)) - vec2(0.0, 40.0 * look.iso().upright_scale());
        assert!(pick(roof).contains(&Selection::Scenery(cottage)), "{:?}", pick(roof));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn things_are_hidden_and_locked_in_the_outliner_and_clicks_go_through_them() {
        let mut h = village("marks");
        h.run();
        let (uid, feet) = {
            let e = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "elder").unwrap();
            (e.uid, vec2(e.x, e.y))
        };
        let elder = Selection::Entity(uid);
        let under = |h: &Harness<'static, State>| {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            s.view.things_at(&s.ws, map, s.view.look().to_screen(feet - vec2(0.0, 8.0)))
        };
        assert!(under(&h).contains(&elder), "the elder is hit where he stands");
        let steps = h.state().ws.timeline.done.len();
        // The eye: hidden, he is no longer hit; the menu's *Show all* brings him back.
        h.get_by_label("Hide elder").click();
        h.run();
        assert!(h.state().ws.view_marks("village", false).entities.contains(&uid));
        assert!(!under(&h).contains(&elder));
        assert!(h.query_all_by_label("Show elder").next().is_some(), "the eye now shows him again");
        assert!(h.state().view.status(&h.state().ws, "village").contains("hidden=1 locked=0"));
        h.get_by_label("Outliner menu").click();
        h.run();
        h.get_by_label("Show all").click();
        h.run();
        assert!(h.state().ws.view_marks("village", false).is_empty());
        // The lock: still there, but a click goes through him.
        h.get_by_label("Lock elder").click();
        h.run();
        assert!(!under(&h).contains(&elder));
        h.get_by_label("Unlock elder").click();
        h.run();
        assert!(under(&h).contains(&elder));
        // A group's eye hides every row of it.
        let characters = h.state().ws.doc.as_ref().unwrap().map.entities.iter().filter(|e| e.kind == EntityKind::Character).count();
        h.get_by_label("Hide all Characters").click();
        h.run();
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), characters);
        assert!(h.query_all_by_label("Show all Characters").next().is_some());
        // The script's word works on the selection; none of it was a step of the history.
        h.state_mut().view.sel = vec![elder];
        {
            let s = h.state_mut();
            let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
            s.view.act(&mut parts, "village", "show");
        }
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), characters - 1);
        assert_eq!(h.state().ws.timeline.done.len(), steps);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn lights_are_listed_and_a_hidden_lamp_gives_no_light() {
        let mut h = village("lights");
        h.run();
        // The lights of the view as the picture gets them: what is hidden gives none.
        let lights = |h: &Harness<'static, State>| {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            let hidden = s.ws.view_marks("village", false);
            let hide = crate::scene::Hide { things: !s.view.layers[2], scenery: !s.view.layers[1], uids: hidden.entities.clone(), slots: hidden.slots(map) };
            Scene { db: &s.ws.project.db, assets: &s.ws.assets, look: s.view.look(), hour: None, softness: 1.0, whole_walls: false, outlined: Default::default() }.lights(map, &hide).len()
        };
        let (lamps, pieces) = {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            (map.entities.iter().filter(|e| e.active && gives_light(&s.ws.project.db, e)).count(), scenery_lights(&s.ws.project.db, map).iter().map(|l| l.1).sum::<usize>())
        };
        let all = lights(&h);
        assert!(lamps > 0 && all == lamps + pieces, "the village has lamps: {lamps} placed, {pieces} of scenery, {all} lights");
        // The group lists them; one lamp's eye takes its light away, and gives it back. (The
        // characters folded away: the Outliner's rows below them are in view.)
        h.get_by_label("Close Characters").click();
        h.run();
        h.get_by_label("Open Lights").click();
        h.run();
        let label = {
            let s = h.state();
            let e = s.ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.active && gives_light(&s.ws.project.db, e)).unwrap();
            if e.name.is_empty() { s.ws.def_label(e.kind, &e.def) } else { e.name.clone() }
        };
        let rows = h.query_all_by_label(&format!("Hide {label}")).count();
        assert!(rows >= 1, "{label} is among the lights");
        h.query_all_by_label(&format!("Hide {label}")).last().unwrap().click();
        h.run();
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), 1);
        assert_eq!(lights(&h), all - 1);
        // Every light hidden at once: the view is dark but for nothing; shown again, all back.
        h.get_by_label("Hide all Lights").click();
        h.run();
        assert_eq!(lights(&h), 0);
        h.get_by_label("Show all Lights").click();
        h.run();
        assert_eq!(lights(&h), all);
        // The layers too: scenery switched off gives no light of its scenery.
        h.state_mut().view.layers[1] = false;
        assert_eq!(lights(&h), lamps);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_schedules_button_makes_the_maps_clicks_add_stops() {
        let mut h = village("stops");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "tomas").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "tomas").click();
        h.run();
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!(h.state().view.stops_edit, Some(uid));
        assert!(h.state().view.status(&h.state().ws, "village").contains(&format!("stops=e{uid}")));
        // Waypoints and stops are not added at the same time; the button again ends it.
        h.get_by_label("Add waypoints").click();
        h.run();
        assert_eq!((h.state().view.route_edit, h.state().view.stops_edit), (Some(uid), None));
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!((h.state().view.route_edit, h.state().view.stops_edit), (None, Some(uid)));
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!(h.state().view.stops_edit, None);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Props placed freely (0.42): a chest dragged goes where the pointer takes it, to the pixel;
    /// with Ctrl it lands on a tile, with Ctrl+Shift on half tiles; R turns it 15 degrees,
    /// Alt+R one, Shift+R back; a chair (a seat: it keeps the grid) turns by quarters.
    #[test]
    fn a_free_prop_is_dragged_to_the_pixel_or_snapped_and_turned_by_keys() {
        let mut h = village("free");
        h.run();
        h.state_mut().ws.run_line("map.place prop chest 30 40").unwrap();
        h.state_mut().ws.run_line("map.place prop chair 34 40").unwrap();
        h.state_mut().ws.history_frame(None);
        let ts = h.state().ws.ts();
        let (chest, chair) = {
            let map = &h.state().ws.doc.as_ref().unwrap().map;
            let last = |def: &str| map.entities.iter().filter(|e| e.def == def).map(|e| e.uid).max().unwrap();
            (last("chest"), last("chair"))
        };
        assert!(h.state().ws.turns_freely(Selection::Entity(chest)) && !h.state().ws.turns_freely(Selection::Entity(chair)));
        let feet = |h: &Harness<'static, State>, uid: u32| h.state().ws.doc.as_ref().unwrap().map.entity(uid).map(|e| vec2(e.x, e.y)).unwrap();
        let start = feet(&h, chest);
        assert_eq!(start, vec2(30.5 * ts, 41.0 * ts - rustpg_engine::grid::FEET_INSET));
        h.state_mut().view.cam = Some((start, 2.0));
        h.state_mut().view.sel = vec![Selection::Entity(chest)];
        h.run();
        // A drag from the chest's tile, by a third of a tile across and a fifth down.
        let drag = |h: &mut Harness<'static, State>, from: (f32, f32), by: (f32, f32), mods: egui::Modifiers| {
            let ts = h.state().ws.ts();
            let (a, b) = (h.state().view.window_pos(ts, from.0, from.1), h.state().view.window_pos(ts, from.0 + by.0, from.1 + by.1));
            h.event(egui::Event::ModifiersChanged(mods));
            h.hover_at(a);
            h.run();
            h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: mods });
            h.run();
            for k in 1..=4 {
                h.hover_at(a + (b - a) * (k as f32 / 4.0));
                h.run();
            }
            h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: mods });
            h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            h.run();
            h.run();
        };
        drag(&mut h, (30.0, 40.0), (0.33, 0.2), egui::Modifiers::NONE);
        let now = feet(&h, chest);
        let moved = now - start;
        assert!((moved.x - 0.33 * ts).abs() <= 1.5 && (moved.y - 0.2 * ts).abs() <= 1.5, "free: to the pixel, moved by {moved:?}");
        assert_eq!(now, now.round(), "whole pixels");
        assert_eq!(h.state().view.sel, vec![Selection::Entity(chest)]);
        // Ctrl: on a tile (its feet at the tile's foot), Ctrl+Shift: on half tiles.
        let ctrl = egui::Modifiers::COMMAND | egui::Modifiers::CTRL;
        drag(&mut h, (now.x / ts - 0.5, (now.y - 2.0) / ts - 0.5), (1.4, 0.1), ctrl);
        let snapped = feet(&h, chest);
        assert_eq!((snapped.y + rustpg_engine::grid::FEET_INSET) % ts, 0.0, "on a tile: {snapped:?}");
        assert_eq!(snapped.x % (ts / 2.0), 0.0, "{snapped:?}");
        drag(&mut h, (snapped.x / ts - 0.5, (snapped.y - 2.0) / ts - 0.5), (0.6, 0.3), ctrl | egui::Modifiers::SHIFT);
        let half = feet(&h, chest);
        assert_eq!(((half.y + rustpg_engine::grid::FEET_INSET) % (ts / 2.0), half.x % (ts / 2.0)), (0.0, 0.0), "on half tiles: {half:?}");
        assert!(half != snapped);
        // The status line says where it stands and how it is turned.
        assert!(h.state().view.status(&h.state().ws, "village").contains(&format!("placed=[{},{}@0]", half.x, half.y)), "{}", h.state().view.status(&h.state().ws, "village"));
        // R, Alt+R, Shift+R on the canvas (it has the keys once it was pressed on).
        let degrees = |h: &Harness<'static, State>, uid: u32| h.state().ws.degrees_of(Selection::Entity(uid)).unwrap();
        h.key_press(egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 15);
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 16);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 1);
        assert!(h.state().view.status(&h.state().ws, "village").contains("@1]"));
        // Each turn a step: undone one by one.
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(degrees(&h, chest), 16);
        // The chair keeps to quarter turns.
        h.state_mut().view.sel = vec![Selection::Entity(chair)];
        let was = degrees(&h, chair);
        h.key_press(egui::Key::R);
        h.run();
        assert_eq!((degrees(&h, chair) - was).rem_euclid(90), 0);
        assert_ne!(degrees(&h, chair), was);
        assert!(h.state().view.status(&h.state().ws, "village").contains("q]"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Place tool's *Along a line* (0.43): switched on in the panel, a drag places the railing along the line as one
    /// step, each piece turned to it (the railing is long north to south: turned a quarter back on a line east).
    #[test]
    fn a_drag_places_a_prop_along_a_line() {
        let mut h = village("along");
        h.run();
        let ts = h.state().ws.ts();
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "pier_railing".into()));
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        assert!(h.state().view.status(&h.state().ws, "village").contains("along=off"));
        h.get_by_label("Along a line").click();
        h.run();
        assert!(h.state().view.status(&h.state().ws, "village").contains("along=on:own"), "{}", h.state().view.status(&h.state().ws, "village"));
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 40.0), h.state().view.window_pos(ts, 34.0, 40.0));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        assert_eq!(decor(&h).len(), before, "nothing placed while dragging");
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        let now = decor(&h);
        assert_eq!(now.len(), before + 4, "4 tiles of a railing 32 long: {}", h.state().ws.status.0);
        assert!(now[before..].iter().all(|d| d.degrees() == 270), "{:?}", &now[before..]);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        assert_eq!(h.state().view.sel.len(), 4, "the pieces stay selected");
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(decor(&h).len(), before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Along a line* with a prop that keeps quarter turns (the wooden fence): a slanted drag is held to the row it runs
    /// along most, in the preview while dragging and when placed (no staircase of pieces).
    #[test]
    fn a_slanted_drag_of_a_fence_is_held_to_a_row() {
        let mut h = village("along-held");
        h.run();
        let ts = h.state().ws.ts();
        assert!(h.state().ws.project.db.prop("wood_fence").is_some_and(editor_core::along::keeps_quarters));
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "wood_fence".into()));
        h.state_mut().view.place_along = true;
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 40.0), h.state().view.window_pos(ts, 35.0, 41.5));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        // The preview's line: from the start to the end held to the start's row.
        let s = h.state();
        let Some(Drag::Along { from, .. }) = s.view.drag.as_ref() else { panic!("dragging along a line") };
        let from = *from;
        let line = s.view.along_line(&s.ws, "wood_fence", Some(from), s.view.along_end(&s.ws, s.view.hover.unwrap()));
        assert_eq!(line.len(), 2);
        assert_eq!(line[1].y, line[0].y, "held to the row: {line:?}");
        assert!(line[1].x - line[0].x > 4.0 * ts, "{line:?}");
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        let now = decor(&h);
        assert!(now.len() > before, "placed: {}", h.state().ws.status.0);
        assert!(now[before..].iter().all(|d| d.y == now[before].y && d.degrees() % 90 == 0), "one row: {:?}", &now[before..]);
        assert!(h.state().ws.status.0.contains("held to rows and columns"), "{}", h.state().ws.status.0);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Along a line* by clicks: each click a corner (the status says how many), a click on the last corner again (as the
    /// second click of a double click) or Enter places the whole line as one step; Backspace takes the last corner back,
    /// Esc lets go of them all; a click is a press let go within a few pixels.
    #[test]
    fn clicks_set_the_corners_of_a_line() {
        let mut h = village("along-clicks");
        h.run();
        let ts = h.state().ws.ts();
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "pier_railing".into()));
        h.state_mut().view.place_along = true;
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        let click = |h: &mut Harness<'static, State>, x: f32, y: f32| {
            let at = h.state().view.window_pos(ts, x, y);
            h.hover_at(at);
            h.run();
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
            h.run();
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
            h.run();
            h.run();
        };
        let status = |h: &Harness<'static, State>| h.state().view.status(&h.state().ws, "village");
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        // Three corners: nothing placed yet, the status counts them.
        click(&mut h, 30.0, 38.0);
        click(&mut h, 34.0, 38.0);
        click(&mut h, 34.0, 41.0);
        assert!(status(&h).contains("along=on:own:corners3"), "{}", status(&h));
        assert_eq!(decor(&h).len(), before, "nothing placed before the line is finished");
        assert_eq!(h.state().ws.timeline.done.len(), steps);
        // Backspace takes the last back, a click sets another.
        h.key_press(egui::Key::Backspace);
        h.run();
        assert!(status(&h).contains(":corners2"), "{}", status(&h));
        click(&mut h, 34.0, 42.0);
        assert!(status(&h).contains(":corners3"), "{}", status(&h));
        // The last corner clicked again (a double click's second click): the whole line, one step, 4 + 4 pieces.
        click(&mut h, 34.0, 42.0);
        let now = decor(&h);
        assert_eq!(now.len(), before + 8, "{}", h.state().ws.status.0);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        assert!(!status(&h).contains(":corners"), "{}", status(&h));
        assert_eq!(h.state().view.sel.len(), 8, "the pieces stay selected");
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(decor(&h).len(), before, "undone whole");
        // Esc lets go of the corners: nothing placed.
        click(&mut h, 30.0, 38.0);
        click(&mut h, 33.0, 38.0);
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(!status(&h).contains(":corners"), "{}", status(&h));
        assert_eq!(decor(&h).len(), before);
        assert_eq!(h.state().view.place, Some((RefKind::Prop, "pier_railing".into())), "the first Esc only lets go of the corners");
        // Enter places the corners set (two: one row of 3).
        click(&mut h, 30.0, 38.0);
        click(&mut h, 33.0, 38.0);
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        assert_eq!(decor(&h).len(), before + 3, "{}", h.state().ws.status.0);
        assert!(!status(&h).contains(":corners"));
        // A drag without corners still places at once.
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 44.0), h.state().view.window_pos(ts, 32.0, 44.0));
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
        assert_eq!(decor(&h).len(), before + 3 + 2, "{}", h.state().ws.status.0);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A label near the canvas's edge is moved inside it, whole; one that fits stays put.
    #[test]
    fn a_label_is_kept_inside_the_canvas() {
        let canvas = egui::Rect::from_min_max(egui::pos2(100.0, 50.0), egui::pos2(600.0, 400.0));
        let at = |x: f32, y: f32, w: f32| egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(w, 16.0));
        assert_eq!(inside(at(300.0, 200.0, 120.0), canvas), egui::Vec2::ZERO);
        // Cut off at the left: moved right until its left edge is the canvas's.
        let r = at(120.0, 200.0, 120.0);
        assert_eq!(r.translate(inside(r, canvas)).min.x, 100.0);
        // At the right and the bottom: moved back in.
        let r = at(590.0, 398.0, 120.0);
        let moved = r.translate(inside(r, canvas));
        assert_eq!((moved.max.x, moved.max.y), (600.0, 400.0));
        // Wider than the canvas: its start is kept in view.
        let r = at(150.0, 200.0, 900.0);
        assert_eq!(r.translate(inside(r, canvas)).min.x, 100.0);
    }
}
