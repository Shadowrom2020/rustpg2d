//! The model workshop's 3D view: the model drawn by the game's own pass from any side (a drag turns
//! it, the wheel zooms), its skeleton over it in the pose shown, a bone picked by a click, and any clip
//! its files hold played, paused and looked at in a moment.
//!
//! A clip is made here too: a new one or a copy, its bones turned and moved by numbers or by the gimbal on the picked one (three arrows along
//! its axes, three rings about them: `editor_core::gimbal`), keyed, the keys on a strip of time under it, saved into the model's file of made clips and given to an animation. All of that is
//! `editor_core::clipedit`; the clip edited is shown by value, as the game will draw it once it is saved. A pose is copied out of
//! any clip shown and pasted, also mirrored. A picked hand, foot or paw has a square on it: dragged, the two bones above it follow.
//! What is posed is keyed at the playhead or, *Apply to all keys*, given to every key those bones have. *Holds* puts an item of the project
//! into its hand, on its arm or its back, where the game puts it.
//!
//! A piece (hair, a helmet, a cloak) is shown on a body it fits and has the gimbal too: there it moves, turns and, by a number, sizes the piece on
//! the picked bone, for every body or for the one seen (`editor_core::partfit`).
//!
//! A figure, while none of its clips is edited, has two bars across the picked bone instead: they make its flesh wider or narrower (`proportions.rs`).
//!
//! While the pointer is over the view, Ctrl+Z and Ctrl+Y are the edited clip's own.
//!
//! The pose, its joints' places and the camera are the engine's (`Models::clip_pose`, `Orbit`): the
//! picture and what is drawn over it go through the same matrix.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use eframe::egui_wgpu::RenderState;
use editor_core::clipedit::Grip;
use editor_core::gimbal::{Act, Axes, Gimbal, Handle, Pull, LETTER, LETTERS};
use editor_core::modelcheck::{BASE, EXTRAS};
use editor_core::partfit::{FitGrip, SIZES};
use editor_core::Workspace;
use gfx::prelude::Vec3;
use rustpg_engine::defs::Appearance;
use rustpg_engine::defs::{Database, EquipSlot, ItemDef};
use rustpg_engine::render::model::{ClipOf, ClipPose, Gear, Orbit};

/// The picture's size.
const SIZE: egui::Vec2 = vec2(440.0, 380.0);
/// Degrees a point of a drag turns.
const TURN: f32 = 0.5;
/// The least and the most zoom.
const ZOOM: (f32, f32) = (0.5, 10.0);
/// A click further than this from every bone picks none (window points).
const NEAR: f32 = 30.0;
/// The gimbal's X, Y and Z; each has its letter too.
const AXES: [Color32; 3] = [Color32::from_rgb(255, 105, 95), Color32::from_rgb(120, 225, 100), Color32::from_rgb(110, 165, 255)];
/// The square on a picked hand, foot or paw that takes hold of it, and how large it is drawn (window points).
const HOLD: (f32, f32) = (18.0, 11.0);
/// The strip's names, a row's height, the rows shown before they scroll (window points).
const NAMES: f32 = 130.0;
const ROW: f32 = 18.0;
const ROWS: f32 = 198.0;
/// The script's words that are this view's (`ModelStage::word` hands them on).
pub const WORDS: [&str; 40] = [
    "turn", "zoom", "pan", "centre", "bone", "boneat", "bones", "holds", "clip", "time", "play", "pause", "loop", "newclip", "copyclip", "editclip", "deleteclip", "pose", "move", "reach", "key", "keyall", "unkey", "movekey", "keyat", "length", "clipfps", "plays", "saveclip", "discardclip", "copypose", "paste", "pastemirrored",
    "mirrorclip", "axes", "gimbal", "undo", "redo", "fit", "build",
];

pub struct ModelView {
    pub orbit: Orbit,
    /// The clip shown, by its name; None = the model at rest.
    pub clip: Option<String>,
    /// The moment shown, in seconds.
    pub time: f32,
    pub playing: bool,
    pub looping: bool,
    /// The picked bone's name.
    pub bone: Option<String>,
    /// The skeleton is drawn over the model.
    pub bones: bool,
    /// The item it holds or has on its back, by its id.
    pub holds: Option<String>,
    /// The name typed for a new clip or a copy.
    pub name: String,
    /// What making clips said last.
    pub said: String,
    /// Whose axes the gimbal on the picked bone follows.
    pub axes: Axes,
    /// The gimbal in the window, as last drawn.
    pub gimbal: Option<Gimbal>,
    /// One of its handles being dragged: how far, the bone as it was taken hold of, the gimbal as it was seen then.
    pull: Option<(Pull, Held, Gimbal)>,
    /// How many of its drags were begun on a piece: each is a step of its own.
    drags: u32,
    /// How wide and deep the bones of a figure are: the bars on the picked one, the rows beside the picture.
    pub build: crate::proportions::Proportions,
    /// The body a piece is seen on; None = the first it fits.
    pub body: Option<String>,
    /// The piece whose bone was picked for it when it was first shown.
    begun: Option<String>,
    /// The picked bone being dragged by its square: how far the pointer took hold beside it, and the place it had, whose plane it stays in.
    hold: Option<(egui::Vec2, Vec3)>,
    /// A key being dragged on its row: its bone, where it was, where it is.
    key: Option<(String, f32, f32)>,
    /// Asked for from further down the page: scrolled to when it is drawn next.
    reveal: bool,
    /// The bone whose row was last brought into view on the strip.
    row: Option<String>,
    /// Where the keys are in the window, for the script.
    marks: Vec<(String, f32, egui::Pos2)>,
    /// The window's clock at the last frame (the time runs on by what passed since).
    last: Option<f64>,
    /// Where the joints are in the window, for clicks and the script, and in the model's space.
    places: Vec<(String, egui::Pos2, Vec3)>,
    /// The sphere round the model the view looks at (`ClipPose::middle`, `radius`), as last drawn.
    sphere: (Vec3, f32),
    /// A clip shown by value instead of one of the model's (*Carry clips over*: as this model would play it).
    pub given: Option<rustpg_engine::model::Clip>,
    /// The picture's size and its name.
    size: egui::Vec2,
    called: &'static str,
    /// Nothing is edited in it.
    alone: bool,
    screen: Option<gfx::Screen>,
    input: gfx::input::Input,
    texture: Option<(crate::thumbs::Registered, (u32, u32))>,
}

impl Default for ModelView {
    fn default() -> ModelView {
        ModelView { orbit: Orbit::default(), clip: None, time: 0.0, playing: false, looping: true, bone: None, bones: true, holds: None, name: String::new(), said: String::new(), axes: Axes::Local, gimbal: None, pull: None, drags: 0, build: Default::default(), body: None, begun: None, hold: None, key: None, reveal: false, row: None, marks: Vec::new(), last: None, places: Vec::new(), sphere: Default::default(), given: None, size: SIZE, called: "The model in 3D", alone: false, screen: None, input: Default::default(), texture: None }
    }
}

/// What the gimbal took hold of: a bone of the clip edited, or a piece on its bone.
enum Held {
    Bone(Grip),
    Piece(FitGrip),
}

impl Held {
    /// The model's height in its own units.
    fn height(&self) -> f32 {
        match self {
            Held::Bone(g) => g.height,
            Held::Piece(g) => g.height,
        }
    }

    /// Where the gimbal is and its three axes, in the model's space.
    fn seen(&self) -> (Vec3, [Vec3; 3]) {
        match self {
            Held::Bone(g) => (g.place, g.toward),
            Held::Piece(g) => (g.place, g.toward),
        }
    }
}

/// Three numbers of a bone or a piece (`what` X, Y and Z) in a row; whether one was changed.
fn numbers(ui: &mut egui::Ui, what: &str, v: &mut [f32; 3], range: f32, speed: f32, decimals: usize) -> bool {
    let mut changed = false;
    for (k, axis) in LETTERS.iter().enumerate() {
        let r = ui.add(egui::DragValue::new(&mut v[k]).range(-range..=range).speed(speed).max_decimals(decimals).prefix(format!("{axis} ")));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("{what} {axis}")));
        changed |= r.changed();
    }
    changed
}

/// Item `id` where a figure has it: a shield or a lantern in the left hand, a backpack on its back, a weapon, a tool and anything else
/// in the hand its kind goes in.
fn holding(db: &Database, id: Option<&str>) -> Gear {
    let Some(d) = id.and_then(|id| db.item(id)) else { return Gear::default() };
    let item = Some(d.id.clone());
    let gear = Gear { ready: true, ..Default::default() };
    match d.equip_slot() {
        Some(EquipSlot::Offhand) => Gear { offhand: item, ..gear },
        Some(EquipSlot::Back) => Gear { back: item, ..gear },
        _ => Gear { weapon: item, ..gear },
    }
}

/// An item's name; with its id when another has the same.
fn item_label(db: &Database, d: &ItemDef) -> String {
    let name = if d.name.is_empty() { &d.id } else { &d.name };
    if db.items.iter().filter(|o| o.model.is_some() && o.name == d.name).count() > 1 { format!("{name} ({})", d.id) } else { name.clone() }
}

/// `yaw` degrees as -180 to 180.
fn wrapped(yaw: f32) -> f32 {
    (yaw + 180.0).rem_euclid(360.0) - 180.0
}

/// The clips the shown model's files hold, mapped to an animation or not, and the one being edited: name and seconds.
fn clips(ws: &Workspace, id: &str, look: &Appearance) -> Vec<(String, f32)> {
    let mut all = ws.assets.models.info(&look.model).map(|i| i.clips).unwrap_or_default();
    if let Some(e) = ws.made.edits.get(id) {
        match all.iter_mut().find(|c| c.0 == e.clip.name) {
            Some(c) => c.1 = e.clip.duration,
            None => all.push((e.clip.name.clone(), e.clip.duration)),
        }
    }
    all
}

/// A place of the window as the gimbal has it, and back.
fn flat(p: egui::Pos2) -> gfx::prelude::Vec2 {
    gfx::prelude::vec2(p.x, p.y)
}

fn spot(p: gfx::prelude::Vec2) -> egui::Pos2 {
    pos2(p.x, p.y)
}

/// What the strip of time was asked for.
enum OnStrip {
    /// A key clicked: its bone and moment.
    Go(String, f32),
    Pick(String),
    Move(String, f32, f32),
}

impl ModelView {
    /// A view that is a picture alone, `size` large, whose owner says what it shows and when ([`ModelView::picture`]).
    pub fn beside(called: &'static str, size: egui::Vec2) -> ModelView {
        ModelView { called, size, alone: true, ..Default::default() }
    }

    /// The picture alone: turned, moved and zoomed by the pointer, a bone picked by a click.
    pub fn picture(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, look: &Appearance) {
        self.canvas(ui, ws, rs, id, look);
    }

    /// How long the clip shown lasts (0 at rest).
    fn seconds(&self, clips: &[(String, f32)]) -> f32 {
        self.clip.as_ref().and_then(|n| clips.iter().find(|c| c.0 == *n)).map_or(0.0, |c| c.1)
    }

    /// Whether the clip shown is the one being edited.
    fn editing(&self, ws: &Workspace, id: &str) -> bool {
        !self.alone && self.clip.is_some() && ws.made.edits.get(id).map(|e| &e.clip.name) == self.clip.as_ref()
    }

    /// Whether what is shown is a piece, which the gimbal fits on the body it is seen on.
    fn fits(&self, ws: &Workspace, id: &str) -> bool {
        !self.alone && ws.project.db.model(id).is_some_and(|d| d.part.is_some())
    }

    /// Whether the picked bone of what is shown is made wider or narrower here: a figure's, while the clip shown isn't edited.
    fn builds(&self, ws: &Workspace, id: &str) -> bool {
        !self.alone && !self.editing(ws, id) && ws.build_can(id)
    }

    /// A piece just shown: the bone it is set by is picked, so the gimbal is on it, and seen near in the middle (a hat's arrow upwards would leave the picture).
    fn begin_fit(&mut self, ws: &Workspace, id: &str, look: &Appearance) {
        if self.fits(ws, id) && self.begun.as_deref() != Some(id) {
            if let Ok(now) = ws.fit_now(id, &look.model, None) {
                (self.bone, self.begun) = (Some(now.fit.bone), Some(id.to_string()));
                if self.orbit == Orbit::default() && self.centre(ws, id, look).is_ok() {
                    self.orbit.zoom = 1.8;
                }
            }
        }
    }

    /// What the gimbal on `bone`, whose joint is at `joint` in the pose shown, takes hold of now.
    fn hold_of(&self, ws: &Workspace, id: &str, look: &Appearance, bone: &str, joint: gfx::prelude::Mat4) -> Result<Held, String> {
        if self.fits(ws, id) {
            return ws.fit_grip(id, &look.model, bone, self.axes, joint).map(Held::Piece);
        }
        ws.clip_grip(id, bone, self.axes, self.time).map(Held::Bone)
    }

    /// The same, of the pose shown.
    fn take(&self, ws: &Workspace, id: &str, look: &Appearance, bone: &str) -> Result<Held, String> {
        let pose = self.pose(ws, id, look).ok_or("the model isn't loaded")?;
        let joint = pose.joints.iter().find(|j| j.name == bone).ok_or_else(|| format!("no bone {bone} is shown"))?;
        self.hold_of(ws, id, look, bone, joint.place)
    }

    /// `seen=YAW,ELEVATIONxZOOM [pan=X,Y] bone=NAME|- clip=NAME|- at=S/S playing|paused [loop] [bones=off] [holds=ITEM]` for scripts; while a clip is
    /// edited ` edit=NAME keys=N rows=N fps=N [axes=local|parent turned=X,Y,Z moved=X,Y,Z] [reach=X,Y,Z] [held=turn|move:AXIS:AMOUNT] facing=DEGREES undo=N redo=N saved|unsaved [posed=BONE,…@S]` after it
    /// (`turned`, `moved`: the picked bone from its rest, `held`: the gimbal's handle being dragged; `reach`: where the picked hand, foot or paw is; `facing`: how far the game turns the whole clip to face the front where an animation plays it without *Keep as made*, else 0; `undo`, `redo`: the steps in the clip;
    /// `posed`: not keyed yet); of a piece ` on=BODY fit=own|every|none by=BONE moved=X,Y,Z turned=X,Y,Z size=N [axes=parent] [held=…]` (`Workspace::fit_status`). With a pose copied ` copied=CLIP@S` (`copied=rest`) before that.
    /// A figure's proportions begin it: `build=N [width=N depth=N] … ` ([`crate::proportions::Proportions::status`]).
    pub fn status(&self, ws: &Workspace, id: &str, look: &Appearance) -> String {
        let o = &self.orbit;
        let zoom = (o.zoom * 100.0).round() / 100.0;
        let p = o.panned();
        let pan = if o.pan == Default::default() { String::new() } else { format!(" pan={:.2},{:.2}", p.x + 0.0, p.y + 0.0) };
        let name = |n: &Option<String>| n.clone().unwrap_or("-".into());
        let held = self.pull.as_ref().map_or(String::new(), |(p, ..)| match p.handle.act {
            Act::Turn => format!(" held=turn:{}:{:.1}", LETTERS[p.handle.axis].to_lowercase(), p.amount),
            Act::Move => format!(" held=move:{}:{:.3}", LETTERS[p.handle.axis].to_lowercase(), p.amount),
        });
        let edit = match (ws.made.edits.get(id), ws.assets.models.model(id)) {
            _ if self.fits(ws, id) => format!("{}{}{held}", ws.fit_status(id, &look.model, self.bone.as_deref()), if self.axes == Axes::Parent { " axes=parent" } else { "" }),
            (Some(e), Some(m)) => {
                let rows = e.rows(m);
                let posed = e.not_keyed(m).map_or(String::new(), |(at, b)| format!(" posed={}@{at:.2}", b.join(",")));
                let (undo, redo) = e.steps();
                let now = self.bone.as_ref().filter(|_| self.editing(ws, id)).and_then(|b| ws.clip_bone(id, b, self.time).ok());
                let bone = now.as_ref().map_or(String::new(), |n| {
                    let ([a, b, c], [x, y, z]) = (n.turned, n.moved);
                    format!(" axes={} turned={a:.1},{b:.1},{c:.1} moved={x:.3},{y:.3},{z:.3}", if self.axes == Axes::Local { "local" } else { "parent" })
                });
                let reach = now.and_then(|n| n.place).map_or(String::new(), |[x, y, z]| format!(" reach={x:.2},{y:.2},{z:.2}"));
                format!(" edit={} keys={} rows={} fps={}{bone}{reach}{held} facing={:.0} undo={undo} redo={redo} {}{posed}", e.clip.name, rows.iter().map(|r| r.times.len()).sum::<usize>(), rows.len(), e.fps, ws.clip_turned_in_game(id).map_or(0.0, |t| t.1), if e.saved() { "saved" } else { "unsaved" })
            }
            _ => String::new(),
        };
        let build = if self.alone { String::new() } else { self.build.status(ws, id, self.bone.as_deref()) };
        let copied = ws.made.pose.as_ref().filter(|p| p.model == id).map_or(String::new(), |p| p.from.as_ref().map_or(" copied=rest".into(), |(c, at)| format!(" copied={c}@{at:.2}")));
        format!(
            "{build}seen={:.0},{:.0}x{zoom}{pan} bone={} clip={} at={:.2}/{:.2} {}{}{}{}{copied}{edit}",
            o.yaw,
            o.elevation,
            name(&self.bone),
            name(&self.clip),
            self.time,
            self.seconds(&clips(ws, id, look)),
            if self.playing { "playing" } else { "paused" },
            if self.looping { " loop" } else { "" },
            if self.bones { "" } else { " bones=off" },
            self.holds.as_ref().map_or(String::new(), |i| format!(" holds={i}"))
        )
    }

    /// The script's words ([`WORDS`]): `turn YAW ELEVATION` (degrees) or `turn game`, `zoom N`, `pan X Y`, `centre`, `bone NAME|-`,
    /// `boneat NAME` (where it is in the window), `bones on|off`, `holds ITEM|-` (an item of the project, by its id), `clip NAME|-`, `time SECONDS`, `play`, `pause`,
    /// `loop on|off`; making clips: `newclip NAME`, `copyclip NAME` (of the clip shown), `editclip NAME`, `deleteclip NAME`,
    /// `pose X Y Z` / `move X Y Z` (the picked bone, at the playhead), `reach X Y Z` (the picked hand, foot or paw put there), `key`, `keyall` (what is
    /// posed, given to every key), `axes local|parent`, `gimbal turn|move x|y|z AMOUNT` (the picked bone by a handle of the gimbal, from how it is), `unkey`, `movekey FROM TO`, `keyat SECONDS` (where
    /// the picked bone's key is in the window), `length S`, `clipfps N`, `plays ANIM`, `saveclip`, `discardclip`,
    /// `copypose` (of the clip shown, at the playhead), `paste`, `pastemirrored`, `mirrorclip`, `undo`, `redo`; of a piece, on the body it is seen on:
    /// `fit body ID`, `fit move|turn x|y|z N`, `fit size N`, `fit only`, `fit every`, `fit reset` ([`ModelView::fit_word`]), `gimbal` as of a bone;
    /// of a figure `build …` ([`crate::proportions::Proportions::word`]).
    pub fn word(&mut self, ws: &mut Workspace, id: &str, look: &Appearance, args: &[String]) -> Result<(), String> {
        self.begin_fit(ws, id, look);
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let number = |i: usize, help: &str| arg(i).parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(help.to_string());
        let three = |help: &str| Ok::<_, String>([number(1, help)?, number(2, help)?, number(3, help)?]);
        let rest = args.get(1..).unwrap_or_default().join(" ");
        let bone = self.bone.clone().unwrap_or_default();
        let at = self.time;
        match arg(0) {
            "turn" if arg(1) == "game" => self.orbit = Orbit::default(),
            "turn" => {
                let help = "turn YAW ELEVATION|game";
                (self.orbit.yaw, self.orbit.elevation) = (wrapped(number(1, help)?), number(2, help)?.clamp(-90.0, 90.0));
            }
            "zoom" => self.orbit.zoom = number(1, "zoom NUMBER")?.clamp(ZOOM.0, ZOOM.1),
            "pan" => self.orbit.pan_to(gfx::prelude::vec2(number(1, "pan X Y")?, number(2, "pan X Y")?)),
            "centre" => self.centre(ws, id, look)?,
            "bone" if rest == "-" => self.bone = None,
            "bone" => {
                let bones = ws.assets.models.info(&look.model).map(|i| i.bones).unwrap_or_default();
                self.bone = Some(bones.iter().find(|b| **b == rest).cloned().ok_or_else(|| format!("no bone {rest} (it has {})", bones.join(", ")))?);
            }
            "boneat" => {
                let p = self.place_of(&rest).ok_or_else(|| format!("no bone {rest} is shown"))?;
                println!("[model] {rest}@{:.0},{:.0}", p.x, p.y);
            }
            "bones" => self.bones = arg(1) != "off",
            "axes" => {
                self.axes = match arg(1) {
                    "local" => Axes::Local,
                    "parent" => Axes::Parent,
                    _ => return Err("axes local|parent".into()),
                }
            }
            "holds" if rest == "-" => self.holds = None,
            "holds" => match ws.project.db.item(&rest) {
                None => return Err(format!("no item {rest}")),
                Some(d) if d.model.is_none() => return Err(format!("{rest} has no 3D model: there is nothing to hold")),
                Some(_) => self.holds = Some(rest),
            },
            "clip" if rest == "-" => self.show_clip(None),
            "clip" => {
                let clips = clips(ws, id, look);
                let found = clips.iter().find(|c| c.0 == rest).ok_or_else(|| format!("no clip {rest} (it has {})", clips.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")))?;
                self.show_clip(Some(found.0.clone()));
            }
            "time" => {
                self.time = number(1, "time SECONDS")?.clamp(0.0, self.seconds(&clips(ws, id, look)));
                self.stop(ws, id);
            }
            "play" => {
                let seconds = self.seconds(&clips(ws, id, look));
                if seconds <= 0.0 {
                    return Err("nothing to play: choose a clip first (clip NAME)".into());
                }
                self.play(seconds);
            }
            "pause" => self.stop(ws, id),
            "loop" => self.looping = arg(1) != "off",
            "newclip" => self.begun(ws.clip_new(id, &rest), rest.trim())?,
            "copyclip" => {
                let from = self.clip.clone().ok_or("show the clip to copy first (clip NAME)")?;
                self.begun(ws.clip_copy(id, &from, &rest), rest.trim())?;
            }
            "editclip" => self.begun(ws.clip_open(id, &rest), &rest)?,
            "deleteclip" => self.says(ws.clip_delete(id, &rest))?,
            "saveclip" => self.says(ws.clip_save(id))?,
            "discardclip" => self.says(ws.clip_discard(id))?,
            "plays" => self.says(ws.clip_plays(id, &rest))?,
            "copypose" => self.says(ws.clip_copy_pose(id, self.clip.as_deref(), at))?,
            "keyat" => {
                let t = number(1, "keyat SECONDS")?;
                let p = self.marks.iter().find(|m| m.0 == bone && (m.1 - t).abs() < 0.006).ok_or_else(|| format!("no key of {bone} at {t} s is shown"))?.2;
                println!("[model] key@{:.0},{:.0}", p.x, p.y);
            }
            "fit" => self.fit_word(ws, id, look, args)?,
            "build" => {
                let r = self.build.word(ws, id, &mut self.bone, args);
                self.says(r)?
            }
            "gimbal" if self.fits(ws, id) => {
                let help = "gimbal turn|move x|y|z AMOUNT (degrees, or parts of the body's height)";
                let (handle, amount) = (Handle::named(arg(1), arg(2)).ok_or(help)?, number(3, help)?);
                match self.take(ws, id, look, &bone)? {
                    Held::Piece(g) => self.says(ws.fit_gimbal(id, &g, handle, amount))?,
                    Held::Bone(_) => {}
                }
            }
            w @ ("pose" | "move" | "reach" | "key" | "keyall" | "unkey" | "movekey" | "length" | "clipfps" | "paste" | "pastemirrored" | "mirrorclip" | "undo" | "redo" | "gimbal") => {
                if !self.editing(ws, id) {
                    return Err("the clip shown isn't being edited (newclip, copyclip or editclip NAME)".into());
                }
                ws.clip_rest(id);
                let r = match w {
                    "paste" | "pastemirrored" => ws.clip_paste(id, w == "pastemirrored", at),
                    "mirrorclip" => ws.clip_mirror(id),
                    "undo" | "redo" => ws.clip_step(id, w == "redo"),
                    "pose" => ws.clip_turn(id, &bone, three("pose X Y Z")?, at),
                    "move" => ws.clip_move(id, &bone, three("move X Y Z")?, at),
                    "gimbal" => {
                        let help = "gimbal turn|move x|y|z AMOUNT (degrees, or parts of the model's height)";
                        let (handle, amount) = (Handle::named(arg(1), arg(2)).ok_or(help)?, number(3, help)?);
                        ws.clip_grip(id, &bone, self.axes, at).and_then(|g| ws.clip_gimbal(id, &g, handle, amount))
                    }
                    "reach" => ws.clip_reach(id, &bone, three("reach X Y Z")?, at),
                    "key" => ws.clip_key(id, &bone, at),
                    "keyall" => ws.clip_key_all(id, &bone, at),
                    "unkey" => ws.clip_unkey(id, &bone, at),
                    "movekey" => ws.clip_move_key(id, &bone, number(1, "movekey FROM TO")?, number(2, "movekey FROM TO")?),
                    "length" => ws.clip_length(id, number(1, "length SECONDS")?),
                    _ => ws.clip_fps(id, number(1, "clipfps NUMBER")?),
                };
                self.says(r)?;
            }
            other => return Err(format!("{other}: {}", WORDS.join(", "))),
        }
        Ok(())
    }

    /// `fit …` of [`ModelView::word`]: the numbers are set, not added to.
    fn fit_word(&mut self, ws: &mut Workspace, id: &str, look: &Appearance, args: &[String]) -> Result<(), String> {
        const HELP: &str = "fit body ID | fit move|turn x|y|z NUMBER | fit size NUMBER | fit only | fit every | fit reset";
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let number = |i: usize| arg(i).parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(HELP);
        if !self.fits(ws, id) {
            return Err(format!("{id} is no piece: only what figures wear is moved on a bone"));
        }
        let (body, bone) = (look.model.clone(), self.bone.clone());
        let bone = bone.as_deref();
        let r = match arg(1) {
            "body" => {
                let bodies = ws.piece_bodies(id);
                let found = bodies.iter().find(|b| b.0 == arg(2)).ok_or_else(|| format!("it doesn't fit {} (it fits {})", arg(2), bodies.iter().map(|b| b.0.as_str()).collect::<Vec<_>>().join(", ")))?;
                self.body = Some(found.0.clone());
                return Ok(());
            }
            w @ ("move" | "turn") => {
                let handle = Handle::named(w, arg(2)).ok_or(HELP)?;
                let now = ws.fit_now(id, &body, bone)?.fit;
                let mut v = if w == "move" { now.offset } else { now.turn };
                v[handle.axis] = number(3)?;
                if w == "move" { ws.fit_move(id, &body, bone, v) } else { ws.fit_turn(id, &body, bone, v) }
            }
            "size" => ws.fit_size(id, &body, bone, number(2)?),
            "only" | "every" => ws.fit_scope(id, &body, arg(1) == "only"),
            "reset" => ws.fit_reset(id, &body),
            _ => return Err(HELP.into()),
        };
        self.says(r)
    }

    /// The model in the pose shown (the clip being edited by value, with what is posed and not keyed yet).
    fn pose(&self, ws: &Workspace, id: &str, look: &Appearance) -> Option<ClipPose> {
        let made = if self.editing(ws, id) { ws.clip_shown(id, self.time) } else { None };
        let clip = made.as_ref().or(self.given.as_ref()).map(ClipOf::Given).unwrap_or_else(|| self.clip.as_deref().map_or(ClipOf::Rest, |c| ws.clip_of(&look.model, c)));
        ws.assets.models.clip_pose_with(&ws.project.db, look, &holding(&ws.project.db, self.holds.as_deref()), clip, self.time)
    }

    /// *Centre on the bone*: the picked bone's place in the picture's middle.
    fn centre(&mut self, ws: &Workspace, id: &str, look: &Appearance) -> Result<(), String> {
        let bone = self.bone.clone().ok_or("pick a bone first")?;
        let pose = self.pose(ws, id, look).ok_or("the model isn't loaded")?;
        let joint = pose.joints.iter().find(|j| j.name == bone).ok_or_else(|| format!("no bone {bone} is shown"))?;
        pose.centre(&mut self.orbit, joint.at());
        Ok(())
    }

    /// What making a clip said, for the script too.
    fn says(&mut self, r: Result<String, String>) -> Result<(), String> {
        self.said = r.clone().unwrap_or_else(|e| e);
        r.map(|m| println!("[model] {m}"))
    }

    /// A new clip for animation `anim`, which plays it once it is saved; the view comes into sight for it.
    pub fn make(&mut self, ws: &mut Workspace, id: &str, anim: &str) -> Result<(), String> {
        let (name, said) = ws.clip_make(id, anim)?;
        self.reveal = true;
        self.begun(Ok(said), &name)
    }

    /// Clip `name` is begun or opened: it is shown from its start.
    fn begun(&mut self, r: Result<String, String>, name: &str) -> Result<(), String> {
        let ok = r.is_ok();
        self.says(r)?;
        if ok && self.clip.as_deref() != Some(name) {
            self.show_clip(Some(name.to_string()));
        }
        self.name.clear();
        Ok(())
    }

    /// Stopped: in the clip being edited at a frame or a key.
    fn stop(&mut self, ws: &Workspace, id: &str) {
        self.playing = false;
        if self.editing(ws, id) {
            self.time = ws.made.edits[id].moment(self.time);
        }
    }

    /// Where bone `name` begins in the window, as last drawn.
    pub fn place_of(&self, name: &str) -> Option<egui::Pos2> {
        self.places.iter().find(|p| p.0 == name).map(|p| p.1)
    }

    /// Another clip, from its start; it goes on playing when one played.
    fn show_clip(&mut self, clip: Option<String>) {
        self.playing &= clip.is_some();
        (self.clip, self.time) = (clip, 0.0);
    }

    fn play(&mut self, seconds: f32) {
        if self.time >= seconds {
            self.time = 0.0;
        }
        (self.playing, self.last) = (true, None);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, look: &Appearance) {
        if std::mem::take(&mut self.reveal) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        self.begin_fit(ws, id, look);
        let fits = self.fits(ws, id);
        let clips = clips(ws, id, look);
        // (A clip its files don't hold any more: at rest.)
        if self.clip.as_ref().is_some_and(|n| !clips.iter().any(|c| c.0 == *n)) {
            self.show_clip(None);
        }
        let seconds = self.seconds(&clips);
        self.run(ui, seconds);
        let editing = self.editing(ws, id);
        // (What is dragged or typed is one step of the clip until it is let go of.)
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            ws.clip_rest(id);
        }
        let from = ui.cursor().min;
        ui.horizontal_top(|ui| {
            self.canvas(ui, ws, rs, id, look);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("From every side").strong());
                ui.weak("Drag to turn it, with the right or the middle button to move it; the wheel zooms, a click picks the nearest bone.");
                ui.horizontal(|ui| {
                    if ui.button("As the game sees it").on_hover_text("From 30 degrees above, turned as a figure looking south is on a map").clicked() {
                        self.orbit = Orbit::default();
                    }
                    ui.checkbox(&mut self.bones, "Bones").on_hover_text("Its skeleton drawn over it");
                });
                self.holds_row(ui, ws);
                ui.horizontal(|ui| {
                    ui.label(match &self.bone {
                        Some(b) => format!("Bone: {b}"),
                        None => "No bone is picked".to_string(),
                    });
                    let button = ui.add_enabled(self.bone.is_some(), egui::Button::new("Centre on the bone"));
                    if button.on_hover_text("The picked bone in the picture's middle: the view turns and zooms about it").clicked() {
                        if let Err(e) = self.centre(ws, id, look) {
                            self.said = e;
                        }
                    }
                    if (editing || fits) && self.bone.is_some() {
                        self.axes_row(ui);
                    }
                });
                if fits {
                    self.fit_rows(ui, ws, id, &look.model);
                }
                if self.builds(ws, id) {
                    if let Some(r) = self.build.rows(ui, ws, id, &mut self.bone) {
                        self.said = r.unwrap_or_else(|e| e);
                    }
                }
                ui.add_space(6.0);
                self.clip_row(ui, ws, id, &clips, seconds);
                if seconds > 0.0 && !editing {
                    self.strip(ui, ws, id, seconds);
                }
                if !fits {
                    self.making(ui, ws, id);
                }
            });
        });
        // (The one edited: its keys under it, as wide as the page. Asked again: it may just have been let go of.)
        self.marks.clear();
        if self.editing(ws, id) {
            let seconds = ws.made.edits[id].clip.duration;
            self.strip(ui, ws, id, seconds);
            self.keys(ui, ws, id, Rect::from_min_max(from, ui.min_rect().max));
        }
    }

    /// A piece on its bone: the body it is seen on, whom its fit is for, how far it is moved, turned and sized there.
    fn fit_rows(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, body: &str) {
        ui.add_space(4.0);
        ui.separator();
        ui.label(egui::RichText::new("On its bone").strong()).on_hover_text("Where the piece sits otherwise than its file has it. The file stays as it is; the game draws it as it is seen here, in every clip");
        let bodies = ws.piece_bodies(id);
        let name = bodies.iter().find(|b| b.0 == body).map_or(body.to_string(), |b| b.1.clone());
        ui.horizontal(|ui| {
            let l = ui.label("Seen on").on_hover_text("The figure that wears it in this picture: one of those it fits");
            egui::ComboBox::from_id_salt(("the body of the piece", id)).selected_text(&name).width(190.0).height(320.0).show_ui(ui, |ui| {
                for (b, name) in &bodies {
                    if ui.selectable_label(b == body, format!("{name} ({b})")).clicked() {
                        self.body = Some(b.clone());
                    }
                }
            })
            .response
            .labelled_by(l.id);
        });
        let now = match ws.fit_now(id, body, self.bone.as_deref()) {
            Ok(now) => now,
            Err(e) => {
                ui.weak(e);
                return;
            }
        };
        let mut done = None;
        ui.horizontal(|ui| {
            ui.label("Fitted for").on_hover_text("Whom moving, turning and sizing it here is for");
            let only = format!("{name} alone");
            for (own, text, label, help) in [
                (false, "every figure", "Fitted for every figure", "It sits like this on every figure it fits, but for those with a fit of their own. Chosen where this figure has its own: that one is every figure's then"),
                (true, only.as_str(), "Fitted for this figure alone", "This figure gets a fit of its own, as the piece sits now: what is changed then leaves the others as they are"),
            ] {
                let r = ui.selectable_label(now.own == own, text).on_hover_text(help);
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, now.own == own, label));
                if r.clicked() && now.own != own {
                    done = Some(ws.fit_scope(id, body, own));
                }
            }
            match now.others {
                0 => {}
                1 => drop(ui.weak("1 other has its own")),
                n => drop(ui.weak(format!("{n} others have their own"))),
            }
        });
        let bone = self.bone.clone();
        ui.add_enabled_ui(bone.is_some(), |ui| {
            let step = |ui: &egui::Ui, what: &str| crate::shell::hold_step(ui.ctx(), ("piece fitted", id, body, what));
            ui.horizontal_wrapped(|ui| {
                ui.label("Moved").on_hover_text("Along the X, Y and Z of the picked bone, in parts of the figure's height: 0.01 is about 2 cm on a person. The arrows of the gimbal move it too");
                let mut v = now.fit.offset;
                if numbers(ui, "Move", &mut v, 5.0, 0.0005, 4) {
                    step(ui, "move");
                    done = Some(ws.fit_move(id, body, bone.as_deref(), v));
                }
                ui.label("Turned").on_hover_text("Degrees about the X, Y and Z of the picked bone. The rings of the gimbal turn it too");
                let mut v = now.fit.turn;
                if numbers(ui, "Turn", &mut v, 180.0, 0.5, 1) {
                    step(ui, "turn");
                    done = Some(ws.fit_turn(id, body, bone.as_deref(), v));
                }
            });
            ui.horizontal(|ui| {
                ui.label("Size").on_hover_text("Against its size as built, the same every way, about the picked bone's joint: 1.1 is a tenth larger");
                let mut size = now.fit.scale;
                let r = ui.add(egui::DragValue::new(&mut size).range(SIZES.0..=SIZES.1).speed(0.002).max_decimals(3).prefix("x "));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Size of the piece"));
                if r.changed() {
                    step(ui, "size");
                    done = Some(ws.fit_size(id, body, bone.as_deref(), size));
                }
                let any = now.own || !now.fit.as_built();
                let r = ui.add_enabled(any, egui::Button::new("Reset")).on_hover_text(if now.own { "This figure's own fit goes: the piece sits on it as on every figure" } else { "The piece sits as it was built" });
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, any, "Reset the fit"));
                if r.clicked() {
                    done = Some(ws.fit_reset(id, body));
                }
            });
        });
        if bone.is_none() {
            ui.weak("Pick a bone: the piece is moved along its axes and turned about it.");
        }
        if let Some(r) = done {
            self.said = r.unwrap_or_else(|e| e);
        }
        if !self.said.is_empty() {
            ui.weak(&self.said);
        }
    }

    /// *Gimbal*: whose axes it follows, and how it is dragged.
    fn axes_row(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label("Gimbal").on_hover_text("On the picked bone in the picture: a ring turns it about one axis, an arrow moves it along one. A hand, a foot or a paw takes its limb along; any other bone that is moved leaves its joint. Shift while dragging: ten times finer. Ctrl: in steps of 15 degrees, or of 0.05 of the model's height");
        for (axes, text, name, help) in [(Axes::Local, "Local", "The bone's own axes", "The arrows and rings follow the bone as it is turned"), (Axes::Parent, "Parent", "Its parent's axes", "They follow the bone it hangs on, and stay while it is turned")] {
            let r = ui.selectable_label(self.axes == axes, text).on_hover_text(help);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.axes == axes, name));
            if r.clicked() {
                self.axes = axes;
            }
        }
        ui.weak("Shift: finely, Ctrl: in steps");
    }

    /// *Holds*: the project's items that have a 3D model, by name.
    fn holds_row(&mut self, ui: &mut egui::Ui, ws: &Workspace) {
        let db = &ws.project.db;
        // (One that was deleted meanwhile, or lost its model.)
        if self.holds.as_ref().is_some_and(|i| db.item(i).is_none_or(|d| d.model.is_none())) {
            self.holds = None;
        }
        ui.horizontal(|ui| {
            let l = ui.label("Holds").on_hover_text("An item in its hand, on its arm or its back, where the game puts it: for posing the hands of a bowman or a guard. Only in this picture");
            let shown = self.holds.as_ref().and_then(|i| db.item(i)).map_or("nothing".to_string(), |d| item_label(db, d));
            egui::ComboBox::from_id_salt("what it holds").selected_text(shown).width(190.0).height(320.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.holds.is_none(), "nothing").clicked() {
                    self.holds = None;
                }
                let mut items: Vec<(String, &str)> = db.items.iter().filter(|d| d.model.is_some()).map(|d| (item_label(db, d), d.id.as_str())).collect();
                items.sort_by_key(|i| i.0.to_lowercase());
                for (name, id) in items {
                    if ui.selectable_label(self.holds.as_deref() == Some(id), name).clicked() {
                        self.holds = Some(id.to_string());
                    }
                }
            })
            .response
            .labelled_by(l.id);
        });
    }

    /// Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z over the view (`rect`): the edited clip's own steps, not the project's history. In a field
    /// being typed into they are the field's.
    fn keys(&mut self, ui: &egui::Ui, ws: &mut Workspace, id: &str, rect: Rect) {
        if !ui.rect_contains_pointer(rect) {
            return;
        }
        crate::pixeledit::take_undo(ui.ctx());
        if let Some(redo) = crate::pixeledit::undo_keys(ui).filter(|_| !ui.ctx().text_edit_focused()) {
            self.said = ws.clip_step(id, redo).unwrap_or_else(|e| e);
        }
    }

    /// *Copy pose* of whatever is shown; with the clip edited shown, *Paste* and *Paste mirrored*.
    fn pose_row(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Option<Result<String, String>> {
        let mut done = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copy pose").on_hover_text("How every bone is turned at this moment, and where the hips are: of the clip shown, whichever it is").clicked() {
                self.stop(ws, id);
                done = Some(ws.clip_copy_pose(id, self.clip.as_deref(), self.time));
            }
            let copied = ws.made.pose.as_ref().filter(|p| p.model == id).map(|p| p.said());
            if self.editing(ws, id) {
                for (label, mirror, help) in [("Paste", false, "The copied pose at this moment, with a key of every bone"), ("Paste mirrored", true, "The same with left and right changed over: a raised right arm is a raised left one")] {
                    if ui.add_enabled(copied.is_some(), egui::Button::new(label)).on_hover_text(help).on_disabled_hover_text("Copy a pose first: of this clip or of any other").clicked() {
                        self.stop(ws, id);
                        done = Some(ws.clip_paste(id, mirror, self.time));
                    }
                }
            }
            if let Some(c) = copied {
                ui.weak(format!("Copied: {c}"));
            }
        });
        done
    }

    /// Making clips: a new one, a copy of the one shown, one made before opened; the one edited with the picked bone's numbers,
    /// its length and speed, what plays it, *Save clip* and *Discard*.
    fn making(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) {
        ui.add_space(6.0);
        ui.separator();
        if let Some(why) = ws.clip_refusal(id) {
            ui.weak(format!("No clips are made here: {why}."));
            return;
        }
        let mut done = self.pose_row(ui, ws, id);
        match ws.made.edits.get(id).map(|e| e.clip.name.clone()) {
            None => {
                ui.label(egui::RichText::new("Make a clip").strong());
                ui.horizontal(|ui| {
                    let label = ui.label("Its name");
                    ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(170.0)).labelled_by(label.id);
                });
                let name = self.name.trim().to_string();
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!name.is_empty(), egui::Button::new("New clip")).on_hover_text("An empty clip that starts as the model stands idle").on_disabled_hover_text("Name it first").clicked() {
                        done = Some(self.begun(ws.clip_new(id, &name), &name).map(|()| self.said.clone()));
                    }
                    let Some(shown) = self.clip.clone() else { return };
                    if ui.add_enabled(!name.is_empty(), egui::Button::new(format!("Copy of {shown}"))).on_hover_text("The clip shown stays as it is: a copy under the name typed is changed").on_disabled_hover_text("Name the copy first").clicked() {
                        done = Some(self.begun(ws.clip_copy(id, &shown, &name), &name).map(|()| self.said.clone()));
                    }
                    if ws.made_clips(id).contains(&shown) {
                        if ui.button("Edit clip").on_hover_text(format!("{shown} was made here: its keys are changed")).clicked() {
                            done = Some(self.begun(ws.clip_open(id, &shown), &shown).map(|()| self.said.clone()));
                        }
                        if ui.button("Delete clip").on_hover_text(format!("{shown} leaves the model's file of made clips (Undo brings it back)")).clicked() {
                            done = Some(ws.clip_delete(id, &shown));
                        }
                    }
                });
            }
            Some(name) if !self.editing(ws, id) => {
                ui.horizontal(|ui| {
                    ui.label(format!("{name} is being edited."));
                    if ui.button("Show it").clicked() {
                        self.show_clip(Some(name));
                    }
                });
            }
            Some(name) => done = self.edited(ui, ws, id, &name).or(done),
        }
        if let Some(r) = done {
            self.said = r.unwrap_or_else(|e| e);
        }
        if !self.said.is_empty() {
            ui.weak(&self.said);
        }
    }

    /// The clip being edited: the picked bone, then the clip itself. What was asked of it said.
    fn edited(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, name: &str) -> Option<Result<String, String>> {
        let mut done = None;
        let (saved, in_file, mut length, mut fps, (undo, redo)) = {
            let e = &ws.made.edits[id];
            (e.saved(), e.in_file(), e.clip.duration, e.fps, e.steps())
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Editing {name}")).strong());
            if saved {
                ui.weak("saved");
            } else {
                ui.colored_label(ui.visuals().warn_fg_color, "not saved");
            }
        });
        if let Some(a) = ws.made.edits.get(id).filter(|e| !e.in_file()).and_then(|e| e.for_anim.as_ref()) {
            ui.weak(format!("Once it is saved, {} plays it.", crate::modelshop::anim_label(a)));
        }
        match self.bone.clone().map(|b| (ws.clip_bone(id, &b, self.time), b)) {
            None => {
                ui.weak("Pick a bone: click it in the picture, or its name under it.");
            }
            Some((Err(e), _)) => {
                ui.weak(e);
            }
            Some((Ok(now), bone)) => {
                ui.add_enabled_ui(!self.playing, |ui| {
                    // (In one row where it is wide enough: *Save clip* stays in sight.)
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Turned").on_hover_text("Degrees round the bone's own X, Y and Z from its rest. The rings of the gimbal on it in the picture turn it too");
                        let mut v = now.turned;
                        if numbers(ui, "Turn", &mut v, 180.0, 1.0, 1) {
                            self.stop(ws, id);
                            done = Some(ws.clip_turn(id, &bone, v, self.time));
                        }
                        // (A hand is put in a place: moved by itself it would leave its arm.)
                        if now.place.is_none() || now.moved != [0.0; 3] {
                            let mut v = now.moved;
                            ui.label("Moved").on_hover_text("Parts of the model's height from its rest place, as the body stands at rest: X right, Y up, Z to the front. The game keeps a figure over its feet: of the hips only up and down show. Any other bone leaves its joint: what hangs between is stretched");
                            if numbers(ui, "Move", &mut v, 2.0, 0.002, 3) {
                                self.stop(ws, id);
                                done = Some(ws.clip_move(id, &bone, v, self.time));
                            }
                        }
                        if let Some(mut v) = now.place {
                            ui.label("Place").on_hover_text("Where it is, in parts of the model's height from the floor between its feet: X right, Y up, Z to the front. The two bones above it turn so that it comes there. The square on it in the picture is dragged for the same");
                            if numbers(ui, "Place", &mut v, 3.0, 0.004, 3) {
                                self.stop(ws, id);
                                done = Some(ws.clip_reach(id, &bone, v, self.time));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Key").on_hover_text("The bone keeps how it is at this moment; between its keys it goes from one to the next").clicked() {
                            self.stop(ws, id);
                            done = Some(ws.clip_key(id, &bone, self.time));
                        }
                        // (A hand dragged: its arm is what is posed.)
                        let posed = now.draft || now.place.is_some() && ws.made.edits[id].not_keyed_at(self.time);
                        let r = ui.add_enabled(posed, egui::Button::new("Apply to all keys")).on_hover_text("What was just changed here, changed as much at every key the bone has: for the whole clip instead of this moment. No key is added");
                        if r.on_disabled_hover_text("Turn or move the bone first: the difference is given to all its keys").clicked() {
                            self.stop(ws, id);
                            done = Some(ws.clip_key_all(id, &bone, self.time));
                        }
                        if ui.add_enabled(now.key || now.draft, egui::Button::new("Remove key")).on_disabled_hover_text("The bone has no key at this moment").clicked() {
                            done = Some(ws.clip_unkey(id, &bone, self.time));
                        }
                        match (posed, now.key) {
                            (true, _) => ui.colored_label(ui.visuals().warn_fg_color, "not keyed yet"),
                            (_, true) => ui.weak("a key is here"),
                            _ => ui.weak("between its keys"),
                        };
                    });
                });
            }
        }
        let posed = ws.made.edits[id].not_keyed(ws.assets.models.model(id)?).filter(|(at, _)| (at - self.time).abs() > 1e-3);
        if let Some((at, bones)) = posed {
            ui.weak(format!("Posed at {at:.2} s and not keyed: {}.", bones.join(", ")));
        }
        ui.horizontal(|ui| {
            ui.label("Length");
            let r = ui.add(egui::DragValue::new(&mut length).range(0.02..=60.0).speed(1.0 / fps).fixed_decimals(2).suffix(" s"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Length of the clip"));
            if r.changed() {
                done = Some(ws.clip_length(id, length));
            }
            ui.label("Speed");
            let r = ui.add(egui::DragValue::new(&mut fps).range(1.0..=60.0).speed(0.25).max_decimals(0).suffix(" a second")).on_hover_text("Frames a second it is drawn with: keys lie on them");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Frames a second of the clip"));
            if r.changed() {
                done = Some(ws.clip_fps(id, fps.round()));
            }
        });
        ui.horizontal(|ui| {
            // (Named apart from the project's Undo and Redo.)
            for (text, name, steps, again) in [("Undo", "Undo in the clip", undo, false), ("Redo", "Redo in the clip", redo, true)] {
                let r = ui.add_enabled(steps > 0, egui::Button::new(text)).on_hover_text(format!("{} ({}, with the pointer over the view). The project's history has the clip once it is saved", if again { "What was taken back of this clip, again" } else { "This clip's last change taken back" }, if again { "Ctrl+Y" } else { "Ctrl+Z" }));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, steps > 0, name));
                if r.clicked() {
                    done = Some(ws.clip_step(id, again));
                }
            }
            if ui.button("Mirror the clip").on_hover_text("Left and right changed over in the whole clip, its keys where they are").clicked() {
                done = Some(ws.clip_mirror(id));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Plays");
            let played = ws.clip_played_by(id, name);
            let mut pick = None;
            ui.add_enabled_ui(in_file, |ui| {
                egui::ComboBox::from_id_salt(("clip plays", id)).selected_text(if played.is_empty() { "no animation".to_string() } else { played.iter().map(|a| crate::modelshop::anim_label(a)).collect::<Vec<_>>().join(", ") }).width(190.0).show_ui(ui, |ui| {
                    let own = ws.project.db.model(id).map(|d| d.clips.iter().map(|c| c.anim.clone()).collect::<Vec<_>>()).unwrap_or_default();
                    let known = || BASE.iter().chain(EXTRAS.iter()).map(|a| a.to_string());
                    for a in known().chain(own.into_iter().filter(|a| !known().any(|k| k == *a))) {
                        if ui.selectable_label(played.contains(&a), crate::modelshop::anim_label(&a)).on_hover_text(crate::modelshop::anim_help(&a)).clicked() {
                            pick = Some(a);
                        }
                    }
                })
                .response
                .on_hover_text("The animation that plays this clip in the game, in place of the one it plays now")
                .on_disabled_hover_text("Save the clip first: the game plays it from its file")
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, in_file, "The animation it plays as"));
            });
            if let Some(a) = pick {
                done = Some(ws.clip_plays(id, &a));
            }
        });
        if let Some((anims, by)) = ws.clip_turned_in_game(id) {
            let anims: Vec<String> = anims.iter().map(|a| crate::modelshop::anim_label(a)).collect();
            ui.weak(format!("As {} the game turns the whole clip by {by:.0} degrees so that it faces the front. Keep as made, in the animation's row, plays it as it is here.", anims.join(", ")));
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!saved, egui::Button::new("Save clip")).on_hover_text(format!("Into {} beside the model, which plays it from there. Every model drawn from the same file has it in its lists too. Undo takes it back", ws.project.db.model(id).map(editor_core::clipedit::made_file).unwrap_or_default())).clicked() {
                done = Some(ws.clip_save(id));
            }
            let (text, help) = if saved { ("Close clip", "It is no longer edited") } else { ("Discard", "What isn't saved of it is dropped") };
            if ui.button(text).on_hover_text(help).clicked() {
                done = Some(ws.clip_discard(id));
            }
        });
        done
    }

    /// The time runs on while the clip plays.
    fn run(&mut self, ui: &egui::Ui, seconds: f32) {
        let now = ui.input(|i| i.time);
        self.playing &= seconds > 0.0;
        if self.playing {
            self.time += self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1) as f32);
            if self.time >= seconds {
                if self.looping {
                    self.time %= seconds;
                } else {
                    (self.time, self.playing) = (seconds, false);
                }
            }
            ui.ctx().request_repaint();
        }
        self.last = Some(now);
        self.time = self.time.clamp(0.0, seconds);
    }

    /// The clip shown, *Play* / *Pause*, *Loop* and the time.
    fn clip_row(&mut self, ui: &mut egui::Ui, ws: &Workspace, id: &str, clips: &[(String, f32)], seconds: f32) {
        const REST: &str = "At rest";
        if clips.is_empty() {
            ui.weak("Its files hold no clips.");
            return;
        }
        let mut pick = None;
        egui::ComboBox::from_id_salt("the clip shown").selected_text(self.clip.as_deref().unwrap_or(REST)).width(240.0).show_ui(ui, |ui| {
            if ui.selectable_label(self.clip.is_none(), REST).clicked() {
                pick = Some(None);
            }
            for (name, secs) in clips {
                if ui.selectable_label(self.clip.as_ref() == Some(name), format!("{name} ({secs:.2} s)")).clicked() {
                    pick = Some(Some(name.clone()));
                }
            }
        })
        .response
        .on_hover_text("Any clip its files hold, also one no animation plays")
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "The clip shown"));
        if let Some(clip) = pick {
            self.show_clip(clip);
        }
        ui.horizontal(|ui| {
            // (Named apart from the window's Play menu.)
            let (text, name) = if self.playing { ("Pause", "Pause the clip") } else { ("Play", "Play the clip") };
            let r = ui.add_enabled(seconds > 0.0, egui::Button::new(text));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, seconds > 0.0, name));
            if r.clicked() {
                if self.playing {
                    self.stop(ws, id);
                } else {
                    self.play(seconds);
                }
            }
            ui.checkbox(&mut self.looping, "Loop");
            ui.label(format!("{:.2} / {seconds:.2} s", self.time));
        });
    }

    /// The clip's time: a ruler and the playhead, dragged to look at a moment; under it for the clip being edited a row for each
    /// bone with keys, a key clicked (the playhead goes there, its bone is picked) or dragged to another frame.
    fn strip(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, seconds: f32) {
        let edited = self.editing(ws, id);
        let names = if edited { NAMES } else { 0.0 };
        let width = (ui.available_width() - names - 16.0).clamp(200.0, if edited { 1000.0 } else { 640.0 });
        let (whole, _) = ui.allocate_exact_size(vec2(names + width, 30.0), Sense::hover());
        let rect = Rect::from_min_max(pos2(whole.left() + names, whole.top()), whole.max);
        let resp = ui.interact(rect, ui.scope_id().with(("the clip's time", id)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "The clip's time"));
        let p = ui.painter_at(whole);
        let v = ui.visuals().clone();
        p.rect_filled(rect, 3.0, v.extreme_bg_color);
        p.rect_stroke(rect, 3.0, v.widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
        let (left, wide) = (rect.left() + 6.0, rect.width() - 12.0);
        let x_of = |t: f32| left + t / seconds * wide;
        let time_at = |x: f32| ((x - left) / wide * seconds).clamp(0.0, seconds);
        // A tick every tenth of a second (every second in a long clip), a number every fifth.
        let step = if seconds > 6.0 { 1.0 } else { 0.1 };
        for k in 0..=(seconds / step + 1e-3) as u32 {
            let (x, big) = (x_of(k as f32 * step), k % 5 == 0);
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.top() + if big { 9.0 } else { 5.0 })], Stroke::new(1.0_f32, v.weak_text_color()));
            if big {
                p.text(pos2(x + 2.0, rect.top() + 3.0), egui::Align2::LEFT_TOP, format!("{:.1}", k as f32 * step), egui::FontId::proportional(9.0), v.weak_text_color());
            }
        }
        let head = Stroke::new(2.0_f32, if v.dark_mode { Color32::from_rgb(255, 90, 90) } else { Color32::from_rgb(210, 30, 30) });
        p.line_segment([pos2(x_of(self.time), rect.top()), pos2(x_of(self.time), rect.bottom())], head);
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
            self.time = time_at(at.x);
            self.stop(ws, id);
        }
        let Some((rows, fps)) = ws.assets.models.model(id).filter(|_| edited).map(|m| (ws.made.edits[id].rows(m), ws.made.edits[id].fps)) else { return };
        p.text(whole.left_center(), egui::Align2::LEFT_CENTER, "Bones with keys", egui::FontId::proportional(12.0), v.weak_text_color());
        let mut ask = None;
        egui::ScrollArea::vertical().id_salt(("clip rows", id)).max_height(ROWS).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows {
                let (r, _) = ui.allocate_exact_size(vec2(names + width, ROW), Sense::hover());
                // (A bone just picked in the picture: its row is brought into view.)
                if self.bone.as_ref() == Some(&row.bone) && self.row != self.bone {
                    self.row = self.bone.clone();
                    ui.scroll_to_rect(r, None);
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let picked = self.bone.as_ref() == Some(&row.bone);
                let p = ui.painter_at(r);
                if picked {
                    p.rect_filled(r, 0.0, v.selection.bg_fill.gamma_multiply(0.45));
                }
                p.line_segment([r.left_bottom(), r.right_bottom()], v.widgets.noninteractive.bg_stroke);
                let name = ui.interact(Rect::from_min_size(r.min, vec2(names - 4.0, ROW)), ui.scope_id().with(("row", &row.bone)), Sense::click());
                name.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("Row of {}", row.bone)));
                p.text(r.left_center() + vec2(2.0, 0.0), egui::Align2::LEFT_CENTER, &row.bone, egui::FontId::proportional(12.0), v.text_color());
                if name.clicked() {
                    ask = Some(OnStrip::Pick(row.bone.clone()));
                }
                p.line_segment([pos2(x_of(self.time), r.top()), pos2(x_of(self.time), r.bottom())], Stroke::new(1.0_f32, head.color));
                for (k, t) in row.times.iter().enumerate() {
                    let held = self.key.as_ref().filter(|h| h.0 == row.bone && h.1 == *t).map(|h| h.2);
                    let at = pos2(x_of(held.unwrap_or(*t)), r.center().y);
                    let mark = ui.interact(Rect::from_center_size(pos2(x_of(*t), at.y), vec2(10.0, ROW - 2.0)), ui.scope_id().with(("key", &row.bone, k)), Sense::click_and_drag());
                    mark.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Key of {} at {t:.2} s", row.bone)));
                    let here = picked && (t - self.time).abs() < 1e-3;
                    let color = if here { Color32::from_rgb(90, 220, 255) } else if mark.hovered() || held.is_some() { v.strong_text_color() } else { Color32::from_rgb(230, 190, 90) };
                    p.add(egui::Shape::convex_polygon(vec![at + vec2(0.0, -5.0), at + vec2(5.0, 0.0), at + vec2(0.0, 5.0), at + vec2(-5.0, 0.0)], color, Stroke::new(1.0_f32, v.extreme_bg_color)));
                    self.marks.push((row.bone.clone(), *t, at));
                    if mark.clicked() {
                        ask = Some(OnStrip::Go(row.bone.clone(), *t));
                    }
                    if let Some(at) = mark.interact_pointer_pos().filter(|_| mark.dragged()) {
                        self.key = Some((row.bone.clone(), *t, ((time_at(at.x) * fps).round() / fps).min(seconds)));
                    }
                    if mark.drag_stopped() {
                        ask = self.key.take().map(|(b, from, to)| OnStrip::Move(b, from, to));
                    }
                }
            }
        });
        match ask {
            Some(OnStrip::Pick(bone)) => self.bone = Some(bone),
            Some(OnStrip::Go(bone, t)) => (self.bone, self.time, self.playing) = (Some(bone), t, false),
            Some(OnStrip::Move(bone, from, to)) => {
                let r = ws.clip_move_key(id, &bone, from, to);
                if r.is_ok() {
                    (self.time, self.playing) = (to, false);
                }
                self.bone = Some(bone);
                self.said = r.unwrap_or_else(|e| e);
            }
            None => {}
        }
    }

    /// The model seen as `orbit` says, its skeleton over it; turned, zoomed and picked on.
    fn canvas(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, look: &Appearance) {
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, self.called));
        // The gimbal on the picked bone, where it was drawn last: a drag begun on one of its handles turns or moves the bone, any other the view.
        // (Or the piece on it.)
        let fits = self.fits(ws, id);
        let editing = self.editing(ws, id) || fits;
        let posed = self.bone.clone().filter(|_| editing && !self.playing).and_then(|b| self.place_of(&b).map(|c| (b, c)));
        let left = egui::PointerButton::Primary;
        let seen = self.gimbal.take().filter(|_| posed.is_some());
        let (mut taken, mut under) = (None, None);
        for (h, at) in seen.iter().flat_map(|g| g.letters()).filter(|(_, at)| rect.contains(spot(*at))) {
            let r = ui.interact(Rect::from_center_size(spot(at), egui::Vec2::splat(LETTER * 2.0)).intersect(rect), ui.scope_id().with(("gimbal", id, h.name())), Sense::drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, h.name()));
            taken = taken.or(r.drag_started_by(left).then_some(h));
            under = under.or(r.hovered().then_some(h));
        }
        // The square on the end of a limb: dragged, the end goes with the pointer in the plane of the view and its limb follows.
        let square = posed.as_ref().filter(|(b, _)| ws.clip_ends_limb(id, b)).map(|(b, c)| {
            let r = ui.interact(Rect::from_center_size(*c, egui::Vec2::splat(HOLD.0)).intersect(rect), ui.scope_id().with(("limb's end", id)), Sense::drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Drag {b}")));
            r.on_hover_and_drag_cursor(egui::CursorIcon::Grab)
        });
        let dragged = square.as_ref().filter(|r| r.dragged_by(left));
        match (dragged, &posed) {
            (Some(r), Some((bone, c))) => {
                if r.drag_started_by(left) {
                    let from = ui.input(|i| i.pointer.press_origin());
                    self.hold = from.zip(self.places.iter().find(|p| p.0 == *bone)).map(|(p, at)| (p - *c, at.2));
                }
                if let (Some((off, through)), Some(p)) = (self.hold, r.interact_pointer_pos()) {
                    let (p, size) = (p - off - rect.min, gfx::prelude::vec2(rect.width(), rect.height()));
                    let to = self.orbit.under(self.sphere.0, self.sphere.1, size, gfx::prelude::vec2(p.x, p.y), through);
                    if let Err(e) = ws.clip_drag(id, bone, to, self.time) {
                        self.said = e;
                    }
                }
            }
            _ => self.hold = None,
        }
        let (origin, pointer, down, keys) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos(), i.pointer.primary_down(), i.modifiers));
        if let (Some(g), Some(from), Some((bone, _))) = (seen, origin, &posed) {
            if resp.drag_started_by(left) {
                taken = g.pick(flat(from));
            }
            if let Some(h) = taken {
                match self.take(ws, id, look, bone) {
                    Ok(grip) => (self.pull, self.drags) = (Some((Pull::new(h, flat(from)), grip, g)), self.drags + 1),
                    Err(e) => self.said = e,
                }
            }
        }
        // (As long as the button is held: the letter it may have been begun on goes elsewhere meanwhile.)
        self.pull = self.pull.take().filter(|_| down && posed.is_some());
        if let (Some((pull, grip, g)), Some(p)) = (&mut self.pull, pointer) {
            if pull.to(g, flat(p), grip.height(), keys.shift, keys.ctrl || keys.command) {
                let r = match grip {
                    Held::Bone(grip) => ws.clip_gimbal(id, grip, pull.handle, pull.amount),
                    Held::Piece(grip) => {
                        crate::shell::hold_step(ui.ctx(), ("piece dragged", id, self.drags));
                        ws.fit_gimbal(id, grip, pull.handle, pull.amount)
                    }
                };
                self.said = r.unwrap_or_else(|e| e);
            }
        }
        if !down && under.is_none() {
            under = resp.hover_pos().and_then(|p| seen.and_then(|g| g.pick(flat(p))));
        }
        if self.pull.is_some() || (under.is_some() && !down) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        // (Of a figure none of whose clips is edited: the bars across the bone.)
        let built = self.bone.clone().filter(|_| !self.playing && self.builds(ws, id));
        let over = resp.interact_pointer_pos().is_some_and(|p| self.build.over(p));
        if let Some(r) = self.build.drag(ui, ws, id, built.as_deref(), &resp) {
            self.said = r.unwrap_or_else(|e| e);
        }
        self.places.clear();
        if self.pull.is_some() || self.build.dragging() {
            // (The view stays as it is.)
        } else if resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) {
            let d = resp.drag_delta();
            self.orbit.pan_by(gfx::prelude::vec2(d.x, d.y), gfx::prelude::vec2(rect.width(), rect.height()));
        } else if resp.dragged_by(left) {
            let d = resp.drag_delta();
            self.orbit.yaw = wrapped(self.orbit.yaw + d.x * TURN);
            self.orbit.elevation = (self.orbit.elevation + d.y * TURN).clamp(-90.0, 90.0);
        }
        if resp.contains_pointer() {
            // (Taken: the page under it doesn't scroll.)
            let scroll = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            self.orbit.zoom = (self.orbit.zoom * 1.1f32.powf((scroll / 50.0).clamp(-3.0, 3.0))).clamp(ZOOM.0, ZOOM.1);
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
        if !ui.is_rect_visible(rect) {
            return;
        }
        let Some(pose) = self.pose(ws, id, look) else { return };
        self.draw(ui, ws, rs, &pose, rect);
        if let Some((texture, _)) = &self.texture {
            painter.image(texture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        // The joints through the matrix the picture was drawn with.
        let to = pose.to_picture(&self.orbit, gfx::prelude::vec2(rect.width(), rect.height()));
        let at: Vec<egui::Pos2> = pose.joints.iter().map(|j| to(j.at())).map(|p| rect.min + vec2(p.x, p.y)).collect();
        self.places = pose.joints.iter().map(|j| (j.name.clone(), j.at())).zip(&at).map(|((n, own), p)| (n, *p, own)).collect();
        self.sphere = (pose.middle, pose.radius);
        if let Some(p) = resp.interact_pointer_pos().filter(|p| resp.clicked() && !over && seen.and_then(|g| g.pick(flat(*p))).is_none()) {
            let flat: Vec<(Option<usize>, [f32; 2])> = pose.joints.iter().zip(&at).map(|(j, p)| (j.parent, [p.x, p.y])).collect();
            self.bone = editor_core::modelcheck::nearest_bone(&flat, [p.x, p.y], NEAR).map(|k| pose.joints[k].name.clone());
        }
        let picked = self.bone.as_ref().and_then(|b| pose.joints.iter().position(|j| j.name == *b));
        let (bone, chosen, edge) = (Color32::from_rgb(230, 190, 90), Color32::from_rgb(90, 220, 255), Color32::from_black_alpha(150));
        // (The picked one last, over the others; with *Bones* off it alone.)
        for own in [false, true] {
            let color = if own { chosen } else { bone };
            let shown = |k: usize| (Some(k) == picked) == own && (own || self.bones);
            for (j, p) in pose.joints.iter().zip(&at) {
                if let Some(q) = j.parent.filter(|q| shown(*q)) {
                    painter.line_segment([at[q], *p], Stroke::new(if own { 5.0_f32 } else { 3.0 }, edge));
                    painter.line_segment([at[q], *p], Stroke::new(if own { 3.0_f32 } else { 1.5 }, color));
                }
            }
            for (k, p) in at.iter().enumerate().filter(|(k, _)| shown(*k)) {
                painter.circle(*p, if Some(k) == picked { 4.5 } else { 2.5 }, color, Stroke::new(1.0_f32, edge));
            }
        }
        if let Some(k) = picked.filter(|_| editing && !self.playing) {
            if let Ok(grip) = self.hold_of(ws, id, look, &pose.joints[k].name, pose.joints[k].place) {
                // (While it is moved the axes stay as they were: a hand turns with its forearm.)
                let toward = self.pull.as_ref().filter(|p| p.0.handle.act == Act::Move).map_or(grip.seen().1, |p| p.1.seen().1);
                // (A bone's is on its joint, a piece's where the piece was moved to from there.)
                let g = Gimbal::seen(|p| to(p) + flat(rect.min), self.orbit.to_viewer(), grip.seen().0, toward);
                self.draw_gimbal(&painter, &g, under.filter(|_| !down));
                self.gimbal = Some(g);
            }
            if let Some(r) = square.as_ref().filter(|_| self.pull.is_none()) {
                let color = if self.hold.is_some() || r.hovered() { Color32::WHITE } else { chosen };
                painter.rect(Rect::from_center_size(at[k], egui::Vec2::splat(HOLD.1)), 1.0, color, Stroke::new(1.5_f32, edge), egui::StrokeKind::Outside);
            }
        }
        if let (Some(k), Some(bone)) = (picked, &built) {
            self.build.draw(&painter, ws, id, (bone, pose.joints[k].place), |p| to(p) + flat(rect.min), self.orbit.to_viewer());
        }
        if let Some(k) = picked {
            let text = painter.layout_no_wrap(pose.joints[k].name.clone(), egui::FontId::proportional(13.0), Color32::WHITE);
            // (Beside the joint, inside the picture; in its corner where the gimbal is on the joint.)
            let beside = if self.gimbal.is_some() || built.is_some() { rect.min + vec2(8.0, 8.0) } else { at[k] + vec2(10.0, -8.0) - vec2(0.0, text.size().y) };
            let p = beside.clamp(rect.min + vec2(4.0, 4.0), (rect.max - text.size() - vec2(4.0, 4.0)).max(rect.min));
            painter.rect_filled(Rect::from_min_size(p, text.size()).expand(3.0), 3.0, Color32::from_black_alpha(180));
            painter.galley(p, text, Color32::WHITE);
        }
        if let Some((pull, p)) = self.pull.as_ref().map(|p| &p.0).zip(pointer) {
            let text = painter.layout_no_wrap(pull.handle.said(pull.amount), egui::FontId::proportional(14.0), Color32::WHITE);
            // (On the side of the pointer away from the joint: what is dragged stays in sight.)
            let from = self.gimbal.map_or(p, |g| spot(g.middle));
            let (left, up) = (p.x < from.x, p.y < from.y);
            let off = vec2(if left { -14.0 - text.size().x } else { 16.0 }, if up { -14.0 - text.size().y } else { 16.0 });
            let p = (p + off).clamp(rect.min + vec2(4.0, 4.0), (rect.max - text.size() - vec2(4.0, 4.0)).max(rect.min));
            painter.rect_filled(Rect::from_min_size(p, text.size()).expand(4.0), 3.0, Color32::from_black_alpha(215));
            painter.galley(p, text, Color32::WHITE);
        }
    }

    /// The gimbal `g`: its rings (the far half faint), its arrows and their letters. The handle `under` the pointer is lit, and while one is dragged the
    /// others are faint.
    fn draw_gimbal(&self, painter: &egui::Painter, g: &Gimbal, under: Option<Handle>) {
        let held = self.pull.as_ref().map(|p| p.0.handle);
        let edge = Color32::from_black_alpha(170);
        let look = |h: Handle| match held {
            Some(o) if o != h => (AXES[h.axis].gamma_multiply(0.3), 1.5_f32, false),
            Some(_) => (Color32::WHITE, 3.5, true),
            None if under == Some(h) => (Color32::WHITE, 3.5, true),
            None => (AXES[h.axis], 2.2, true),
        };
        let line = |a: egui::Pos2, b: egui::Pos2, (color, wide, whole): (Color32, f32, bool)| {
            if whole {
                painter.line_segment([a, b], Stroke::new(wide + 2.0, edge));
            }
            painter.line_segment([a, b], Stroke::new(wide, color));
        };
        // (A ring that is dragged stays as it was taken hold of; the others go with the bone.)
        let of = |h: Handle| self.pull.as_ref().filter(|p| p.0.handle == h && h.act == Act::Turn).map_or(*g, |p| p.2);
        for h in Handle::all().filter(|h| h.act == Act::Turn) {
            let (color, wide, whole) = look(h);
            // (Each half as one line: single pieces would show their ends.)
            for near in [false, true] {
                let mut part: Vec<egui::Pos2> = Vec::new();
                let put = |part: &mut Vec<egui::Pos2>| {
                    let points = std::mem::take(part);
                    if points.len() > 1 && near {
                        if whole {
                            painter.add(egui::Shape::line(points.clone(), Stroke::new(wide + 2.0, edge)));
                        }
                        painter.add(egui::Shape::line(points, Stroke::new(wide, color)));
                    } else if points.len() > 1 {
                        painter.add(egui::Shape::line(points, Stroke::new(1.0_f32, color.gamma_multiply(0.35))));
                    }
                };
                for w in of(h).ring(h.axis).windows(2) {
                    if (w[0].1 && w[1].1) == near {
                        if part.is_empty() {
                            part.push(spot(w[0].0));
                        }
                        part.push(spot(w[1].0));
                    } else {
                        put(&mut part);
                    }
                }
                put(&mut part);
            }
        }
        for h in Handle::all().filter(|h| h.act == Act::Move) {
            let [a, b] = g.arrow(h.axis).map(spot);
            if !g.usable(h) {
                painter.line_segment([a, b], Stroke::new(1.5_f32, AXES[h.axis].gamma_multiply(0.3)));
                continue;
            }
            let (color, wide, whole) = look(h);
            line(a, b, (color, wide, whole));
            let way = (b - a).normalized();
            let across = vec2(-way.y, way.x) * 5.5;
            painter.add(egui::Shape::convex_polygon(vec![b + way * 5.0, b - way * 8.0 + across, b - way * 8.0 - across], color, Stroke::new(1.0_f32, if whole { edge } else { Color32::TRANSPARENT })));
        }
        if let Some((pull, _, g)) = self.pull.as_ref().filter(|p| p.0.handle.act == Act::Turn) {
            for to in g.at_ring(pull.handle.axis, pull.from, pull.amount) {
                line(spot(g.middle), spot(to), (AXES[pull.handle.axis], 1.5, true));
            }
        }
        for (h, at) in g.letters() {
            let (color, _, whole) = look(h);
            if !whole {
                continue;
            }
            // (A ring's letter on a ringed disc, an arrow's on a dark patch beyond its tip: readable over any model.)
            let at = spot(if held == Some(h) && h.act == Act::Turn { continue } else { at });
            if h.act == Act::Turn {
                painter.circle(at, 7.5, Color32::from_rgb(24, 26, 32), Stroke::new(1.5_f32, color));
            } else {
                painter.rect_filled(Rect::from_center_size(at, vec2(14.0, 16.0)), 3.0, edge);
            }
            let size = if h.act == Act::Turn { 11.0 } else { 15.0 };
            painter.text(at, egui::Align2::CENTER_CENTER, LETTERS[h.axis], egui::FontId::proportional(size), color);
        }
    }

    /// Draws the pose through the game's pass into the view's own picture.
    fn draw(&mut self, ui: &egui::Ui, ws: &Workspace, rs: Option<&RenderState>, pose: &ClipPose, rect: Rect) {
        let Some(rs) = rs.filter(|_| ws.gpu != editor_core::Gpu::No) else { return };
        use gfx::prelude::*;
        let ppp = ui.ctx().pixels_per_point();
        let size = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        let mut screen = self.screen.take().unwrap_or_else(|| gfx::Screen::new(size.0, size.1, 1.0));
        screen.resize(size.0, size.1, 1.0);
        let models = &ws.assets.models;
        gfx::with_screen(&mut screen, &mut self.input, || {
            clear_background(Color::from_rgba(32, 34, 40, 255));
            if let Some(picture) = models.clip_picture(pose, &self.orbit, size.0, size.1) {
                gl_use_material(&models.premultiplied_material());
                draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(size.0 as f32, size.1 as f32)), ..Default::default() });
                gl_use_default_material();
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
