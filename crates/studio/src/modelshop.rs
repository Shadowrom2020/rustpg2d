//! The model workshop, at the top of a 3D model's tab: the model as the game draws it, playing
//! any of its animations, and beside it what the check found with the fixes at hand: each
//! animation's clip picked from the clips its files hold, the clips guessed from their names,
//! a rig template for a model without a skeleton.
//!
//! Above them the model in 3D from any side, its skeleton over it, in any clip its files hold (`modelview.rs`).
//!
//! What a model needs and how it is fixed is worked out in `editor_core::modelcheck`.

use eframe::egui::{self, Color32, Sense};
use eframe::egui_wgpu::RenderState;
use editor_core::modelcheck::{self, Checked, BASE, EXTRAS};
use editor_core::Workspace;
use rustpg_engine::defs::Appearance;
use rustpg_engine::entity::Facing;
use rustpg_engine::render::model::Gear;

use crate::charshop::{PREVIEW, SIDES};
use crate::carrywin::{CarryWindow, Place};
use crate::modellacks::Close;

pub struct ModelStage {
    pub facing: Facing,
    pub turning: bool,
    /// The animation shown.
    pub anim: String,
    /// *Take clips from another model…* while it is open.
    pub share: Option<Share>,
    /// *Carry clips over* while it is open.
    pub carry: Option<CarryWindow>,
    /// What adding or taking clips said last.
    pub said: String,
    /// The skeleton seen from the front, the side or above.
    pub view: View,
    /// A joint being dragged: its name, its move when the drag began, where the pointer was.
    grab: Option<(String, [f32; 3], egui::Pos2)>,
    /// Where the skeleton picture is and its scale (window points per model unit), for the
    /// script: the joints' places.
    joints_at: Vec<(String, egui::Pos2)>,
    /// A colour of the texture picked: where it sits is marked on the skeleton picture.
    pub colour: Option<[u8; 3]>,
    /// The name typed for a new colour feature.
    pub feature_name: String,
    /// An animation shown at a moment of its clip (0..1) instead of playing: the blow's place dragged.
    pub moment: Option<(String, f32)>,
    /// The model from any side in any clip, its bones over it.
    pub round: crate::modelview::ModelView,
}

/// Which way the skeleton picture looks at the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Front,
    Side,
    Top,
}

impl View {
    const ALL: [View; 3] = [View::Front, View::Side, View::Top];

    fn label(self) -> &'static str {
        match self {
            View::Front => "Front",
            View::Side => "Side",
            View::Top => "Top",
        }
    }

    /// A point of the model (x right, y up, z front) as across and down in the picture.
    fn flat(self, p: gfx::prelude::glam::Vec3) -> egui::Vec2 {
        match self {
            View::Front => egui::vec2(p.x, -p.y),
            View::Side => egui::vec2(p.z, -p.y),
            View::Top => egui::vec2(p.x, p.z),
        }
    }

    /// A move in the picture (window points / scale) as a move of the model.
    fn depth(self, d: egui::Vec2) -> [f32; 3] {
        match self {
            View::Front => [d.x, -d.y, 0.0],
            View::Side => [0.0, -d.y, d.x],
            View::Top => [d.x, 0.0, d.y],
        }
    }
}

/// "#a1b2c3".
fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Clips taken from another model with the same skeleton: which model, which of its
/// animations (all ticked at first), whether they replace the ones this model has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Share {
    pub source: String,
    pub ticks: std::collections::BTreeMap<String, bool>,
    pub replace: bool,
}

impl Default for ModelStage {
    fn default() -> ModelStage {
        ModelStage { facing: Facing::Down, turning: true, anim: "idle".into(), share: None, carry: None, said: String::new(), view: View::Front, grab: None, joints_at: Vec::new(), colour: None, feature_name: String::new(), moment: None, round: Default::default() }
    }
}

/// The models clips can be taken from: with a skeleton of their own and animations, not pieces.
fn sources(ws: &Workspace, id: &str) -> Vec<(String, String)> {
    ws.project.db.models.iter().filter(|m| m.id != id && m.part.is_none() && m.rig.is_none() && !m.clips.is_empty()).map(|m| (m.id.clone(), if m.name.is_empty() { m.id.clone() } else { m.name.clone() })).collect()
}

/// A file of clips for model `id`: copied into `models/` when it is elsewhere, then played by
/// the model (written at once, with the file).
fn add_clip_file(ws: &mut Workspace, id: &str, file: &std::path::Path) -> String {
    match editor_core::files::import_asset(&ws.project.root, file, "models") {
        Ok(rel) => ws.use_model_file(id, true, &rel),
        Err(e) => format!("{} can't be added: {e:#}", file.display()),
    }
}

/// "attack_2h" -> "Attack 2h".
pub(crate) fn anim_label(anim: &str) -> String {
    let mut c = anim.replace('_', " ");
    if let Some(f) = c.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    c
}

/// What was changed in the rows of the animations.
enum RowDoes {
    /// The animation's clip (None: none any more).
    Play(String, Option<String>),
    Fps(String, f32),
    /// *Keep as made*.
    AsMade(String, bool),
}

/// What an animation is played for.
pub(crate) fn anim_help(anim: &str) -> &'static str {
    match anim {
        "walk" => "Walking: every figure needs it",
        "idle" => "Standing still: every figure needs it",
        "attack" => "A blow, a shot, a spell: every figure needs it",
        "hurt" => "Just hit: every figure needs it",
        "die" => "Defeated: played once as it falls, its last frame held while it lies (knocked out, downed). Without it a defeated figure vanishes in a flash and one lying down is its standing pose on its side",
        "sit" => "On a chair or a bench",
        "sleep" => "Lying in a bed",
        "fish" | "farm" | "craft" | "chop" | "mine" | "sweep" | "read" => "At work: characters seen doing it at their spot, the player gathering",
        "attack_1h" | "attack_2h" | "attack_thrust" | "attack_bow" | "attack_cast" | "attack_unarmed" => "The blow with a weapon of that kind (an item's Attack animation names it)",
        "idle_1h" | "idle_2h" => "The battle stance with a weapon of that kind",
        "block_shield" | "block_weapon" => "A blow blocked or parried",
        "sneak" => "Sneaking",
        "carry" | "walk_carry" => "Standing or walking with a prop carried in both arms (without it: the plain idle and walk)",
        "rest_spear" | "walk_spear" => "Standing or walking out of a fight with a spear or polearm in hand, held upright (without it: the plain idle and walk)",
        _ => "An animation of its own: scripts and routes play it by this name",
    }
}

impl ModelStage {
    /// The look the model is shown as: itself, or for a piece the figure chosen for it, else the first it fits, wearing it.
    fn look(&self, ws: &Workspace, id: &str) -> Appearance {
        let db = &ws.project.db;
        match db.model(id).and_then(|m| m.part.as_ref()) {
            Some(part) => {
                let chosen = self.round.body.as_ref().filter(|b| db.model(b).is_some() && (part.fits.is_empty() || part.fits.contains(b)));
                let body = chosen.or_else(|| part.fits.iter().find(|b| ws.assets.models.has(b))).cloned().or_else(|| db.models.iter().find(|m| m.playable && m.part.is_none()).map(|m| m.id.clone())).unwrap_or_default();
                let mut a = Appearance { model: body, ..Default::default() };
                a.parts.insert(part.slot.clone(), id.to_string());
                ws.assets.models.look_of(&a)
            }
            None => Appearance { model: id.to_string(), ..Default::default() },
        }
    }

    /// The script's line: `ID ok|problemsN|not loaded clips=N rig=own|TEMPLATE@TURN|none [joints=N] anims=[walk=Clip …] missing=[…] shown=ANIM`
    /// (`joints=` the rig template's joints moved by hand; on a model of the figure kit `kit=` what was changed by hand, `Workspace::kit_status`), with *Carry clips over* open what it shows ([`CarryWindow::status`]), then the 3D view's ([`crate::modelview::ModelView::status`]).
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        let Some(def) = ws.project.db.model(id) else { return "-".into() };
        let c = ws.model_checked(id);
        if let Some(e) = &c.error {
            return format!("{id} not loaded: {e}");
        }
        let rig = match &def.rig {
            Some(r) => format!("{}@{}", r.template, r.turn),
            None if c.rigged => "own".to_string(),
            None => "none".to_string(),
        };
        let anims: Vec<String> = def.clips.iter().map(|m| format!("{}={}@{}", m.anim, m.clip, m.fps)).collect();
        let kept: Vec<&str> = def.clips.iter().filter(|m| m.as_made).map(|m| m.anim.as_str()).collect();
        let kept = if kept.is_empty() { String::new() } else { format!(" kept=[{}]", kept.join(" ")) };
        let joints = def.rig.as_ref().map_or(0, |r| r.joints.len());
        let joints = if joints > 0 { format!(" joints={joints}") } else { String::new() };
        let hits: Vec<String> = def.clips.iter().filter(|m| rustpg_engine::model::has_hit(&m.anim)).map(|m| format!("{}@{:.2}", m.anim, m.hit_point())).collect();
        let features: Vec<String> = def.features.iter().map(|f| format!("{}:{}", f.name, f.shades.len())).collect();
        let colour = self.colour.map_or(String::new(), |c| format!(" colour={}", hex(c)));
        let lacks = ws.model_lacks(id).map_or("-".to_string(), |l| l.count().to_string());
        let carry = self.carry.as_ref().map_or(String::new(), |c| format!(" {}", c.status(ws, id)));
        let kit = ws.kit_status(id);
        let kit = if kit.is_empty() { kit } else { format!(" {kit}") };
        format!(
            "{id} {} clips={} rig={rig}{joints} anims=[{}]{kept} missing=[{}] shown={} view={} hits=[{}] features=[{}]{colour}{kit} lacks={lacks}{carry} {}",
            if c.problems() == 0 { "ok".to_string() } else { format!("problems{}", c.problems()) },
            c.clips.len(),
            anims.join(" "),
            c.missing.join(" "),
            self.anim,
            self.view.label().to_lowercase(),
            hits.join(" "),
            features.join(" "),
            self.round.status(ws, id, &self.look(ws, id))
        )
    }

    /// The script's words: `play ANIM CLIP|-`, `fps ANIM N`, `asmade ANIM on|off` (*Keep as made*), `guess`, `rig TEMPLATE|- [TURN]`,
    /// `joint JOINT DX DY DZ` (a joint of the rig template moved, in parts of the height) or
    /// `joint JOINT -` (put back),
    /// `face front|left|back|right|turn`, `anim NAME`, `check` (prints the check's lines),
    /// `clips FILE` (a file of clips added), `share SOURCE [ANIM…] [replace]` (clips taken from
    /// another model with the same skeleton; no animations named: all of them), `lacks` (prints what the
    /// model still lacks), `kit` (prints what was changed by hand on a model of the figure kit) and `kit putback clips|fits|build`, `make ANIM` and `carry ANIM` (its *Make it* and *Carry over…*); `carryfrom SOURCE`, `carryfrom library [ID]`, `carryfrom file [PATH]`, `bonemap [BONE PARTNER|-]`, `bonemap guess`, `carryover [CLIP[=ANIM]…]`,
    /// `carryclose` and the open window's ([`CarryWindow::word`]); the 3D view's
    /// ([`crate::modelview::ModelView::word`]).
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        match arg(0) {
            "" => {}
            // (`play` alone plays the 3D view's clip, `play ANIM CLIP` gives an animation its clip.)
            w if crate::modelview::WORDS.contains(&w) && (w != "play" || args.len() == 1) => {
                let look = self.look(ws, id);
                self.round.word(ws, id, &look, args)?
            }
            "play" => ws.model_play(id, arg(1), Some(arg(2)).filter(|c| !c.is_empty() && *c != "-"))?,
            "fps" => ws.model_fps(id, arg(1), arg(2).parse().map_err(|_| "fps ANIM NUMBER")?)?,
            "asmade" => match arg(2) {
                "on" | "off" => ws.model_as_made(id, arg(1), arg(2) == "on")?,
                _ => return Err("asmade ANIM on|off".into()),
            },
            "lacks" => match ws.model_lacks(id) {
                Some(l) => l.lines().iter().for_each(|l| println!("[model] {l}")),
                None => println!("[model] {id} is no figure: the game asks it for nothing"),
            },
            "kit" => println!("[model] {}", crate::kitblock::word(ws, id, args)?),
            "make" => self.close(ws, id, Close::Make(arg(1).to_string()))?,
            "carry" => self.close(ws, id, Close::Carry(editor_core::clipedit::anim_name(arg(1))))?,
            "carryfrom" => {
                // (For the animation it was opened for, when it is open.)
                if self.carry.is_none() || !matches!(arg(1), "library" | "file") {
                    self.open_carry(ws, id, None)?;
                }
                let path = args[2.min(args.len())..].join(" ");
                let Some(c) = self.carry.as_mut() else { return Ok(()) };
                match (arg(1), path.as_str()) {
                    ("library", "") => c.turn_to(ws, Place::Library),
                    ("file", "") => c.turn_to(ws, Place::File),
                    ("library", from) => c.take_from_library(ws, id, from)?,
                    ("file", path) => c.take_from_file(ws, id, &editor_core::files::typed_path(path))?,
                    (source, _) => c.take_from(ws, id, source)?,
                }
            }
            "carryclose" => self.shut_carry(ws),
            w if w.starts_with("carry") || w == "bonemap" => {
                let c = self.carry.as_mut().filter(|c| !c.source.is_empty()).ok_or("open the window with a model first: carryfrom SOURCE | library ID | file PATH")?;
                let source = c.source.clone();
                match (w, arg(1)) {
                    ("bonemap", "") => ws.bone_map_lines(id, &source)?.iter().for_each(|l| println!("[model] {l}")),
                    ("bonemap", "guess") => println!("[model] {} bones found a partner", ws.bone_map_guess(id, &source)?.paired()),
                    ("bonemap", bone) if !arg(2).is_empty() => {
                        println!("[model] {}", ws.bone_map_set(id, &source, bone, Some(arg(2)).filter(|f| *f != "-"))?);
                        c.pick(bone);
                    }
                    ("bonemap", _) => return Err("bonemap [BONE PARTNER|-] | bonemap guess".into()),
                    ("carryover", _) => {
                        // (Clips named: those alone; else what is ticked.)
                        if args.len() > 1 {
                            c.ticks = args[1..].iter().map(|a| a.split_once('=').map_or((a.clone(), String::new()), |(c, a)| (c.to_string(), a.to_string()))).collect();
                        }
                        self.said = c.carry(ws, id)?;
                        self.shut_carry(ws);
                        println!("[model] {}", self.said);
                    }
                    _ => c.word(ws, args)?,
                }
            }
            "guess" => println!("[model] guessed: {}", ws.model_guess(id)?.join(" ")),
            "rig" => ws.model_rig(id, arg(1), arg(2).parse().ok())?,
            "joint" if arg(2) == "-" => ws.model_joint(id, arg(1), None)?,
            "joint" => {
                let n = |i: usize| arg(i).parse::<f32>().map_err(|_| "joint JOINT DX DY DZ | joint JOINT -".to_string());
                ws.model_joint(id, arg(1), Some([n(2)?, n(3)?, n(4)?]))?
            }
            "face" => match SIDES.iter().find(|(_, l)| l.eq_ignore_ascii_case(arg(1))) {
                Some((f, _)) => (self.facing, self.turning) = (*f, false),
                None if arg(1) == "turn" => self.turning = true,
                None => return Err("face front|left|back|right|turn".into()),
            },
            "anim" => self.anim = arg(1).to_string(),
            "check" => {
                let c = ws.model_checked(id);
                for (problem, line) in &c.lines {
                    println!("[model] {} {line}", if *problem { "!" } else { " " });
                }
            }
            "clips" => {
                self.said = add_clip_file(ws, id, std::path::Path::new(&args[1..].join(" ")));
                println!("[model] {}", self.said);
            }
            "share" => {
                let replace = args.iter().any(|a| a == "replace");
                let anims: Vec<String> = args.iter().skip(2).filter(|a| *a != "replace").cloned().collect();
                self.said = ws.share_clips(id, arg(1), &anims, replace)?;
                println!("[model] {}", self.said);
            }
            "mirror" => println!("[model] mirrored {} joint(s)", ws.model_joints_mirror(id)?),
            "view" => self.view = View::ALL.into_iter().find(|v| v.label().eq_ignore_ascii_case(arg(1))).ok_or("view front|side|top")?,
            "jointat" => match self.joints_at.iter().find(|(n, _)| n == arg(1)) {
                Some((n, p)) => println!("[model] {n}@{:.0},{:.0}", p.x, p.y),
                None => return Err(format!("no joint {} is shown (the skeleton's picture shows a rig template's joints)", arg(1))),
            },
            "hit" => ws.model_hit(id, arg(1), if arg(2) == "-" { None } else { Some(arg(2).parse::<f32>().map_err(|_| "hit ANIM 0..1|-")?) })?,
            "colour" | "color" => self.colour = Some(parse_hex(arg(1)).ok_or("colour RRGGBB")?),
            "feature" => {
                let c = parse_hex(arg(1)).ok_or("feature RRGGBB NAME|-")?;
                let name = args[2..].join(" ");
                println!("[model] {}", ws.model_feature_color(id, c, Some(name.as_str()).filter(|n| !n.is_empty() && *n != "-"))?);
            }
            other => return Err(format!("model {other}: play, fps, asmade, lacks, kit, make, carry, carryfrom, bonemap, carryclip, carryturn, carrytick, carryreplace, carryover, carryclose, guess, rig, joint, mirror, view, jointat, hit, colour, feature, face, anim, check, clips, share, {}", crate::modelview::WORDS.join(", "))),
        }
        Ok(())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, id: &str) {
        let Some(def) = ws.project.db.model(id).cloned() else { return };
        let checked = ws.model_checked(id);
        if checked.error.is_none() {
            let look = self.look(ws, id);
            self.round.show(ui, ws, rs, id, &look);
            ui.separator();
        }
        ui.horizontal_top(|ui| {
            // (Under the preview: the skeleton seen flat, its joints dragged.)
            ui.vertical(|ui| {
                self.preview(ui, ws, rs, thumbs, id, &def);
                if checked.error.is_none() {
                    ui.add_space(6.0);
                    self.skeleton(ui, ws, id, &def);
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                if let Some(e) = &checked.error {
                    ui.label(egui::RichText::new("Workshop").strong());
                    if rs.is_some() {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                        ui.weak("Its file is named under Files below. Reload art (Assets menu) reads it again once it is there.");
                    } else {
                        ui.weak("Models are looked over where the editor can draw them.");
                    }
                    return;
                }
                self.check(ui, ws, id, &def, &checked);
                if let Some(r) = crate::kitblock::show(ui, ws, id) {
                    self.said = r.unwrap_or_else(|e| e);
                }
                if let Some(l) = ws.model_lacks(id) {
                    ui.add_space(6.0);
                    let refusal = ws.clip_refusal(id);
                    if let Some(c) = crate::modellacks::show(ui, id, &l, &checked.clips, refusal.as_deref()) {
                        if let Err(e) = self.close(ws, id, c) {
                            ws.set_status(e);
                        }
                    }
                }
                if !checked.piece {
                    ui.add_space(6.0);
                    self.animations(ui, ws, id, &def, &checked);
                    self.hits(ui, ws, id, &def);
                    // (A model on a rig template plays the template's clips.)
                    if checked.rigged && def.rig.is_none() {
                        ui.add_space(6.0);
                        self.more_clips(ui, ws, id);
                    }
                }
                ui.add_space(6.0);
                self.colours(ui, ws, id, &def);
            });
        });
        if let Some(mut c) = self.carry.take() {
            match c.show(ui.ctx(), ws, rs, id) {
                Some(said) => {
                    c.leave(ws);
                    if !said.is_empty() {
                        self.said = said;
                    }
                }
                None => self.carry = Some(c),
            }
        }
    }

    /// *Carry clips over*, for animation `anim` when it is one of the gaps.
    fn open_carry(&mut self, ws: &mut Workspace, id: &str, anim: Option<String>) -> Result<(), String> {
        if let Some(why) = ws.clip_refusal(id) {
            return Err(why);
        }
        self.share = None;
        self.shut_carry(ws);
        self.carry = Some(CarryWindow::new(anim));
        Ok(())
    }

    /// *Carry clips over* closed, what it had opened let go of.
    fn shut_carry(&mut self, ws: &mut Workspace) {
        if let Some(mut c) = self.carry.take() {
            c.leave(ws);
        }
    }

    /// One of what the model lacks is seen to: a clip begun in the 3D view, one of its files mapped, the clips of other models opened
    /// at it.
    fn close(&mut self, ws: &mut Workspace, id: &str, c: Close) -> Result<(), String> {
        match c {
            Close::Make(anim) => self.round.make(ws, id, &anim),
            Close::Play(anim, clip) => {
                ws.model_play(id, &anim, Some(&clip))?;
                self.anim = anim;
                Ok(())
            }
            Close::Carry(anim) => self.open_carry(ws, id, Some(anim)),
        }
    }

    /// The model at rest as a cloud of its points with its skeleton, from the front, the side or
    /// above: a rig template's joints are dragged here (the fit follows at once), *Mirror* gives
    /// the right side the left one's moves; a colour picked below is marked where it sits.
    fn skeleton(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef) {
        self.joints_at.clear();
        let Some(v) = ws.assets.models.rig_view(id) else { return };
        let template = def.rig.is_some();
        let height = (v.hi.y - v.lo.y).max(1e-4);
        ui.horizontal(|ui| {
            for w in View::ALL {
                if ui.selectable_label(self.view == w, w.label()).on_hover_text("The skeleton seen from this way").clicked() {
                    self.view = w;
                }
            }
            if template && ui.button("Mirror").on_hover_text("The left joints' moves given to the right ones, across turned the other way (a left knee raised: the right one too)").clicked() {
                match ws.model_joints_mirror(id) {
                    Ok(n) => ws.set_status(format!("Mirrored {n} joint(s) to the right")),
                    Err(e) => ws.set_status(e),
                }
            }
        });
        let (rect, _) = ui.allocate_exact_size(egui::vec2(260.0, 260.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(28, 30, 36));
        let corners: Vec<egui::Vec2> = (0..8).map(|k| gfx::prelude::glam::vec3(if k & 1 == 0 { v.lo.x } else { v.hi.x }, if k & 2 == 0 { v.lo.y } else { v.hi.y }, if k & 4 == 0 { v.lo.z } else { v.hi.z })).map(|p| self.view.flat(p)).collect();
        let (lo, hi) = corners.iter().fold((egui::vec2(f32::MAX, f32::MAX), egui::vec2(f32::MIN, f32::MIN)), |(lo, hi), c| (lo.min(*c), hi.max(*c)));
        let size = (hi - lo).max(egui::vec2(1e-4, 1e-4));
        let scale = ((rect.width() - 28.0) / size.x).min((rect.height() - 28.0) / size.y);
        let mid = (lo + hi) / 2.0;
        let view = self.view;
        let to = |p: gfx::prelude::glam::Vec3| rect.center() + (view.flat(p) - mid) * scale;
        for p in &v.points {
            painter.circle_filled(to(*p), 1.0, Color32::from_gray(120));
        }
        // A colour picked: the height it sits at, across the picture.
        if let (Some(c), true) = (self.colour, view != View::Top) {
            if let Some((h, _)) = ws.assets.models.texture_heights(id).get(&c) {
                let y = to(gfx::prelude::glam::vec3(0.0, v.lo.y + h * height, 0.0)).y;
                let col = Color32::from_rgb(c[0], c[1], c[2]);
                painter.line_segment([egui::pos2(rect.left() + 4.0, y), egui::pos2(rect.right() - 4.0, y)], egui::Stroke::new(3.0_f32, col));
                painter.text(egui::pos2(rect.right() - 6.0, y - 3.0), egui::Align2::RIGHT_BOTTOM, format!("{} at {h:.2}", hex(c)), egui::FontId::proportional(11.0), Color32::WHITE);
            }
        }
        for (_, p, parent) in &v.joints {
            if let Some(q) = parent.and_then(|k| v.joints.get(k)) {
                painter.line_segment([to(*p), to(q.1)], egui::Stroke::new(1.5_f32, Color32::from_rgb(230, 190, 90)));
            }
        }
        let moved: Vec<String> = def.rig.as_ref().map(|r| r.joints.iter().map(|j| j.joint.clone()).collect()).unwrap_or_default();
        let fine = ui.input(|i| i.modifiers.shift);
        let mut set: Option<(String, [f32; 3])> = None;
        for (name, p, _) in &v.joints {
            let c = to(*p);
            self.joints_at.push((name.clone(), c));
            if !template {
                painter.circle_filled(c, 2.5, Color32::from_rgb(230, 190, 90));
                continue;
            }
            let r = ui.interact(egui::Rect::from_center_size(c, egui::vec2(10.0, 10.0)), egui::Id::unique(("model joint", id, name.as_str())), Sense::drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Joint {name}")));
            let color = if r.hovered() || r.dragged() { Color32::WHITE } else if moved.contains(name) { Color32::from_rgb(255, 140, 80) } else { Color32::from_rgb(230, 190, 90) };
            painter.circle_filled(c, 4.0, color);
            if r.drag_started() {
                let was = def.rig.as_ref().and_then(|rg| rg.joints.iter().find(|j| j.joint == *name)).map_or([0.0; 3], |j| j.offset);
                self.grab = Some((name.clone(), was, r.interact_pointer_pos().unwrap_or(c)));
            }
            if r.dragged() {
                if let (Some((g, was, from)), Some(at)) = (&self.grab, r.interact_pointer_pos()) {
                    if g == name {
                        let d = view.depth((at - *from) / scale);
                        let step = if fine { 0.001 } else { 0.005 };
                        let o = [0, 1, 2].map(|k| ((was[k] + d[k] / height) / step).round() * step);
                        crate::shell::hold_step(ui.ctx(), ("model joint drag", id, name.as_str()));
                        set = Some((name.clone(), o));
                    }
                }
            }
            if r.drag_stopped() {
                self.grab = None;
            }
            r.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(format!("{name}: drag it where the joint belongs (Shift: finer)"));
        }
        if let Some((name, o)) = set {
            if let Err(e) = ws.model_joint(id, &name, Some(o)) {
                ws.set_status(e);
            }
        }
        ui.weak(if template { "Drag a joint where it belongs on the model: the skeleton is fitted again at once." } else { "Its own skeleton: its joints are the file's." });
    }

    /// The colours of its texture, top of the model first: a click picks one (marked on the
    /// skeleton's picture) to make it part of a colour feature, what characters recolour.
    fn colours(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef) {
        let Some(t) = ws.assets.models.texture_image(id) else { return };
        let mut count: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
        for px in t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0) {
            *count.entry([px[0], px[1], px[2]]).or_default() += 1;
        }
        let heights = ws.assets.models.texture_heights(id);
        let mut list: Vec<([u8; 3], u32, Option<f32>)> = count.into_iter().map(|(c, n)| (c, n, heights.get(&c).map(|h| h.0))).collect();
        list.sort_by(|a, b| b.2.unwrap_or(-1.0).total_cmp(&a.2.unwrap_or(-1.0)).then(b.1.cmp(&a.1)));
        list.truncate(96);
        let mut change: Option<([u8; 3], Option<String>)> = None;
        egui::CollapsingHeader::new(format!("Colours on the model ({})", list.len())).id_salt(("model colours", id)).show(ui, |ui| {
            ui.weak("Its texture's colours, the top of the model first. A click picks one: where it sits is marked on the skeleton's picture, and it can be made part of a colour feature (what a character's look recolours).");
            ui.horizontal_wrapped(|ui| {
                for (c, n, h) in &list {
                    let feature = def.features.iter().find(|f| f.shades.contains(c)).map(|f| f.name.clone());
                    let (r, painter) = ui.allocate_painter(egui::vec2(20.0, 20.0), Sense::click());
                    painter.rect_filled(r.rect.shrink(1.0), 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                    if self.colour == Some(*c) {
                        painter.rect_stroke(r.rect, 2.0, egui::Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
                    } else if feature.is_some() {
                        painter.rect_stroke(r.rect, 2.0, egui::Stroke::new(1.0_f32, Color32::from_gray(200)), egui::StrokeKind::Inside);
                    }
                    let name = format!("Colour {}", hex(*c));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    let place = h.map_or("not on its faces".to_string(), |h| format!("at {h:.2} of its height"));
                    let r = r.on_hover_text(format!("{} {place}, {n} pixels{}", hex(*c), feature.map_or(String::new(), |f| format!(", part of {f}"))));
                    if r.clicked() {
                        self.colour = if self.colour == Some(*c) { None } else { Some(*c) };
                    }
                }
            });
            let Some(c) = self.colour else { return };
            ui.horizontal_wrapped(|ui| {
                let own = def.features.iter().find(|f| f.shades.contains(&c)).map(|f| f.name.clone());
                ui.label(format!("{} is {}", hex(c), own.as_ref().map_or("no feature's".to_string(), |f| format!("part of {f}"))));
                for f in &def.features {
                    if own.as_deref() != Some(f.name.as_str()) && ui.button(format!("Part of {}", f.name)).on_hover_text(format!("{} shades: recoloured with them", f.shades.len())).clicked() {
                        change = Some((c, Some(f.name.clone())));
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.feature_name).hint_text("a new feature: hair, skin…").desired_width(140.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The new colour feature's name"));
                if ui.add_enabled(!self.feature_name.trim().is_empty(), egui::Button::new("Make it a feature")).clicked() {
                    change = Some((c, Some(self.feature_name.trim().to_string())));
                    self.feature_name.clear();
                }
                if own.is_some() && ui.button("No feature").on_hover_text("Taken out of its feature: drawn as it is").clicked() {
                    change = Some((c, None));
                }
            });
        });
        if let Some((c, f)) = change {
            match ws.model_feature_color(id, c, f.as_deref()) {
                Ok(said) => ws.set_status(said),
                Err(e) => ws.set_status(e),
            }
        }
    }

    /// Where the blow of each attack (and block) lands in its clip: a strip with the moment
    /// marked, dragged; the preview shows the pose at that moment meanwhile.
    fn hits(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef) {
        let anims: Vec<(String, f32, bool)> = def.clips.iter().filter(|m| rustpg_engine::model::has_hit(&m.anim)).map(|m| (m.anim.clone(), m.hit_point(), m.hit.is_some())).collect();
        if anims.is_empty() {
            return;
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Where the blow lands").strong()).on_hover_text("The attack plays up to this moment while it winds up and on from it in the swing: the moment the weapon hits, the arrow leaves, the shield is up");
        let mut set: Option<(String, Option<f32>)> = None;
        let mut shown = None;
        egui::Grid::new(("model hits", id)).num_columns(3).show(ui, |ui| {
            for (anim, hit, own) in &anims {
                ui.label(anim_label(anim));
                let (rect, r) = ui.allocate_exact_size(egui::vec2(220.0, 18.0), Sense::click_and_drag());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Where the blow of {} lands", anim_label(anim))));
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 3.0, Color32::from_rgb(44, 46, 54));
                let at = self.moment.as_ref().filter(|m| m.0 == *anim).map_or(*hit, |m| m.1);
                p.rect_filled(egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * at, rect.bottom())), 3.0, Color32::from_rgb(70, 90, 120));
                let x = rect.left() + rect.width() * at;
                p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], egui::Stroke::new(3.0_f32, Color32::from_rgb(255, 150, 80)));
                if r.dragged() || r.clicked() {
                    if let Some(q) = r.interact_pointer_pos() {
                        let f = ((q.x - rect.left()) / rect.width()).clamp(0.05, 0.95);
                        shown = Some((anim.clone(), f));
                        crate::shell::hold_step(ui.ctx(), ("model hit", id, anim.as_str()));
                        set = Some((anim.clone(), Some(f)));
                    }
                }
                let r = r.on_hover_text(format!("{:.0} % into the clip{}: drag to where the blow lands; the preview shows that moment", at * 100.0, if *own { "" } else { " (the usual)" }));
                if r.hovered() && shown.is_none() {
                    shown = Some((anim.clone(), at));
                }
                if ui.add_enabled(*own, egui::Button::new("Usual").small()).on_hover_text("Where most clips land their blow").clicked() {
                    set = Some((anim.clone(), None));
                }
                ui.end_row();
            }
        });
        self.moment = shown;
        if let Some((anim, hit)) = set {
            if let Err(e) = ws.model_hit(id, &anim, hit) {
                ws.set_status(e);
            }
        }
    }

    fn preview(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, id: &str, def: &rustpg_engine::defs::ModelDef) {
        let t = ui.input(|i| i.time);
        let facing = if self.turning { SIDES[(t / 1.5) as usize % 4].0 } else { self.facing };
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(PREVIEW, Sense::hover());
            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
            if let Some(rs) = rs.filter(|_| ws.assets.models.has(id)) {
                let look = self.look(ws, id);
                // (An animation it has no clip for is shown standing.)
                let anim = if def.part.is_some() || def.clip_of(&self.anim).is_some() { self.anim.as_str() } else { "idle" };
                // (The blow's moment dragged: the pose at that moment, still.)
                match &self.moment {
                    Some((a, at)) => crate::charshop::draw_figure(ui, rect, ws, rs, thumbs, &look, &Gear::default(), (a.as_str(), *at, true), facing),
                    None => crate::charshop::draw_figure(ui, rect, ws, rs, thumbs, &look, &Gear::default(), (anim, t as f32, false), facing),
                }
            }
            ui.horizontal(|ui| {
                for (f, label) in SIDES {
                    if ui.selectable_label(!self.turning && self.facing == f, label).on_hover_text("Seen from this side").clicked() {
                        (self.facing, self.turning) = (f, false);
                    }
                }
                ui.toggle_value(&mut self.turning, "Turning").on_hover_text("Turns around, a side at a time");
            });
            if def.part.is_some() {
                ui.weak("A piece, shown on a figure it fits.");
            }
        });
    }

    /// What the check found, problems first, each with its fix where there is one.
    fn check(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef, c: &Checked) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Workshop").strong());
            match c.problems() {
                0 => ui.weak("Nothing is wrong."),
                1 => ui.colored_label(ui.visuals().warn_fg_color, "1 thing to see to"),
                n => ui.colored_label(ui.visuals().warn_fg_color, format!("{n} things to see to")),
            };
        });
        for (_, line) in c.lines.iter().filter(|l| l.0) {
            ui.colored_label(ui.visuals().warn_fg_color, format!("• {line}"));
        }
        // No skeleton and no rig template: it can't move. The templates are offered.
        if !c.piece && !c.rigged {
            let templates = ws.rig_templates();
            ui.horizontal(|ui| {
                let l = ui.label("Skeleton").on_hover_text("This model has no bones of its own. A rig template lends it a skeleton and that skeleton's animations: four legs for an animal, wings for a bird…");
                let current = def.rig.as_ref().map(|r| r.template.clone()).unwrap_or_default();
                let shown = templates.iter().find(|t| t.0 == current).map_or_else(|| if current.is_empty() { "none: it stands still".to_string() } else { current.clone() }, |t| t.1.clone());
                let mut pick = None;
                egui::ComboBox::from_id_salt(("rig template", id)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_empty(), "none: it stands still").clicked() {
                        pick = Some(String::new());
                    }
                    for (tid, name) in &templates {
                        if ui.selectable_label(*tid == current, name).clicked() {
                            pick = Some(tid.clone());
                        }
                    }
                })
                .response
                .labelled_by(l.id);
                if let Some(t) = pick.filter(|t| *t != current) {
                    if let Err(e) = ws.model_rig(id, &t, None) {
                        ws.set_status(e);
                    }
                }
                if let Some(rig) = &def.rig {
                    if ui.button("Turn it").on_hover_text(format!("A quarter further (now {}°): it must face the viewer in the front view for the skeleton to sit right", rig.turn)).clicked() {
                        if let Err(e) = ws.model_rig(id, &rig.template, Some(rig.turn + 90.0)) {
                            ws.set_status(e);
                        }
                    }
                }
            });
            if templates.is_empty() {
                ui.weak("The project has no rig templates: the asset library has them (3D models named \"Rig: …\").");
            }
            if def.rig.is_some() {
                Self::joints(ui, ws, id, def);
            }
        }
        egui::CollapsingHeader::new("What it is").id_salt(("model facts", id)).show(ui, |ui| {
            for (_, line) in c.lines.iter().filter(|l| !l.0) {
                ui.weak(line);
            }
        });
    }

    /// The rig template's joints, each moved by hand from where the fit puts it (in parts of
    /// the model's height): three numbers a joint, the moved ones marked, each put back alone or
    /// all at once.
    fn joints(ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef) {
        let Some(rig) = &def.rig else { return };
        let names = ws.rig_joints(id);
        let moved = rig.joints.len();
        let title = match moved {
            0 => "Joints of the skeleton".to_string(),
            1 => "Joints of the skeleton (1 moved)".to_string(),
            n => format!("Joints of the skeleton ({n} moved)"),
        };
        egui::CollapsingHeader::new(title).id_salt(("rig joints", id)).show(ui, |ui| {
            ui.weak("The template's skeleton is stretched over the model. A joint that sits wrong (a knee too high, a head too far back) is moved here: across, up, to the front, in parts of the model's height. The preview shows it at once, as it moves.");
            if names.is_empty() {
                ui.weak("The template isn't loaded: its joints are shown once it is.");
                return;
            }
            let mut set: Option<(String, Option<[f32; 3]>)> = None;
            egui::Grid::new(("rig joints grid", id)).num_columns(5).spacing([6.0, 3.0]).show(ui, |ui| {
                ui.weak("Joint");
                ui.weak("Across");
                ui.weak("Up");
                ui.weak("To the front");
                ui.label("");
                ui.end_row();
                for name in &names {
                    let was = rig.joints.iter().find(|j| j.joint == *name).map(|j| j.offset);
                    let mut v = was.unwrap_or_default();
                    let text = if was.is_some() { egui::RichText::new(format!("{name} (moved)")).strong() } else { egui::RichText::new(name) };
                    ui.label(text);
                    let mut changed = false;
                    for (k, axis) in ["across", "up", "to the front"].iter().enumerate() {
                        let r = ui.add(egui::DragValue::new(&mut v[k]).range(-1.0..=1.0).speed(0.002).fixed_decimals(3)).on_hover_text("Parts of the model's height: 0.1 is a tenth of it");
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("{name} {axis}")));
                        changed |= r.changed();
                    }
                    if changed {
                        crate::shell::hold_step(ui.ctx(), ("rig joint", id, name.as_str()));
                        set = Some((name.clone(), Some(v)));
                    }
                    let reset = ui.add_enabled(was.is_some(), egui::Button::new("Reset").small()).on_hover_text("Where the fit puts it");
                    reset.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, was.is_some(), format!("Reset {name}")));
                    if reset.clicked() {
                        set = Some((name.clone(), None));
                    }
                    ui.end_row();
                }
            });
            if ui.add_enabled(moved > 0, egui::Button::new("Reset all joints")).on_hover_text("Every joint where the fit puts it").clicked() {
                if let Err(e) = ws.model_joints_reset(id) {
                    ws.set_status(e);
                }
            }
            if let Some((name, offset)) = set {
                if let Err(e) = ws.model_joint(id, &name, offset) {
                    ws.set_status(e);
                }
            }
        });
    }

    /// More clips: a file of them, or those of another model with the same skeleton.
    fn more_clips(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) {
        const AT_ONCE: &str = "written at once, with the file";
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("More clips").strong());
            let key = crate::pick::Key::FormFile(egui::Id::unique(("model clips", id)).value());
            if let Some(picked) = crate::pick::browse(ui, key, "Add a file of clips…", &format!("A .glb with animations for this model's skeleton: copied into the project, its clips offered for the animations ({AT_ONCE})"), || crate::pick::Want::File("3D models", &["glb"]), None) {
                self.said = add_clip_file(ws, id, &picked);
            }
            let open = self.share.is_some();
            if ui.selectable_label(open, "Take clips from another model…").on_hover_text(format!("The animations of a model with the same skeleton: a figure of the same kit, the same rig ({AT_ONCE})")).clicked() {
                self.share = if open { None } else { Some(Share::default()) };
            }
            if ui.selectable_label(self.carry.is_some(), "Carry clips over…").on_hover_text("Clips of a model with another skeleton: which bone is which is guessed and corrected by hand, and the clips become this model's own").clicked() {
                if let Err(e) = self.open_carry(ws, id, None) {
                    self.said = e;
                }
            }
        });
        if let Some(mut share) = self.share.take() {
            let mut keep = true;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                let list = sources(ws, id);
                ui.horizontal(|ui| {
                    let l = ui.label("From");
                    let shown = list.iter().find(|m| m.0 == share.source).map_or("pick a model".to_string(), |m| m.1.clone());
                    egui::ComboBox::from_id_salt(("clips from", id)).selected_text(shown).width(220.0).show_ui(ui, |ui| {
                        for (mid, name) in &list {
                            if ui.selectable_label(share.source == *mid, name).clicked() && share.source != *mid {
                                share.source = mid.clone();
                                // (Every animation it has, ticked.)
                                share.ticks = ws.project.db.model(mid).map(|m| m.clips.iter().map(|c| (c.anim.clone(), true)).collect()).unwrap_or_default();
                            }
                        }
                    })
                    .response
                    .labelled_by(l.id);
                });
                if list.is_empty() {
                    ui.weak("No other model has a skeleton of its own and animations.");
                }
                if !share.source.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for (anim, on) in share.ticks.iter_mut() {
                            ui.checkbox(on, anim_label(anim)).on_hover_text(anim_help(anim));
                        }
                    });
                    ui.checkbox(&mut share.replace, "Replace the ones it has").on_hover_text("Off: an animation this model plays already keeps its own clip");
                }
                ui.horizontal(|ui| {
                    let ticked: Vec<String> = share.ticks.iter().filter(|t| *t.1).map(|t| t.0.clone()).collect();
                    if ui.add_enabled(!share.source.is_empty() && !ticked.is_empty(), egui::Button::new("Take them")).on_hover_text(AT_ONCE).clicked() {
                        match ws.share_clips(id, &share.source, &ticked, share.replace) {
                            Ok(said) => {
                                self.said = said;
                                keep = false;
                            }
                            Err(e) => self.said = e,
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
            if keep {
                self.share = Some(share);
            }
        }
        if !self.said.is_empty() {
            ui.weak(&self.said);
        }
    }

    /// Rows of animations: its name (a click shows it played), the clip it plays, how fast.
    #[allow(clippy::too_many_arguments)]
    fn rows(&mut self, ui: &mut egui::Ui, ws: &Workspace, id: &str, def: &rustpg_engine::defs::ModelDef, c: &Checked, salt: &str, anims: &[String], does: &mut Vec<RowDoes>) {
        egui::Grid::new(("model animations", id, salt)).num_columns(5).spacing([8.0, 3.0]).show(ui, |ui| {
            for anim in anims {
                let map = def.clip_of(anim);
                let there = map.is_some_and(|m| c.clips.iter().any(|k| k.0 == m.clip));
                let shown = ui.selectable_label(self.anim == *anim, anim_label(anim)).on_hover_text(format!("{}. Click to see it played.", anim_help(anim)));
                if shown.clicked() {
                    self.anim = anim.clone();
                }
                let text = match map {
                    Some(m) if there => m.clip.clone(),
                    Some(m) => format!("{} (not in its files)", m.clip),
                    None => "no clip".to_string(),
                };
                let text = if there { egui::RichText::new(text) } else { egui::RichText::new(text).color(ui.visuals().warn_fg_color) };
                egui::ComboBox::from_id_salt(("clip of", id, anim)).selected_text(text).width(230.0).show_ui(ui, |ui| {
                    for (clip, secs) in &c.clips {
                        if ui.selectable_label(map.is_some_and(|m| m.clip == *clip), format!("{clip}  ·  {secs:.1} s")).clicked() {
                            does.push(RowDoes::Play(anim.clone(), Some(clip.clone())));
                        }
                    }
                })
                .response
                // (Not the animation's own name: its button beside it has that.)
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("The clip of {}", anim_label(anim))));
                match map {
                    Some(m) => {
                        let mut f = m.fps;
                        if ui.add(egui::DragValue::new(&mut f).range(1.0..=60.0).speed(0.25).suffix(" a second")).on_hover_text("Frames a second it is drawn with: stepped, like pixel animation").changed() {
                            crate::shell::hold_step(ui.ctx(), ("model fps", id, anim.as_str()));
                            does.push(RowDoes::Fps(anim.clone(), f));
                        }
                        // (Offered where it changes something: a clip made here, one the game turns.)
                        if m.as_made || there && (ws.clip_turned(id, &m.clip) != 0.0 || ws.made_clips(id).contains(&m.clip)) {
                            let mut on = m.as_made;
                            let r = ui.checkbox(&mut on, "Keep as made").on_hover_text("The figure faces the way its clip was made. Without it the game turns the whole clip so that its hips and shoulders face the front, as clips out of a library need it");
                            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Keep as made: {}", anim_label(anim))));
                            if r.changed() {
                                does.push(RowDoes::AsMade(anim.clone(), on));
                            }
                        } else {
                            ui.label("");
                        }
                        if !BASE.contains(&anim.as_str()) && ui.small_button("Remove").on_hover_text("The model doesn't play this animation any more").clicked() {
                            does.push(RowDoes::Play(anim.clone(), None));
                        }
                    }
                    None => {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    }

    /// Each animation with the clip it plays, picked from the clips the model's files hold.
    fn animations(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, def: &rustpg_engine::defs::ModelDef, c: &Checked) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Animations").strong());
            ui.weak(match c.clips.len() {
                0 => "its files hold no clips".to_string(),
                1 => "1 clip in its files".to_string(),
                n => format!("{n} clips in its files"),
            });
            let guessable = BASE.iter().chain(EXTRAS.iter()).any(|a| def.clip_of(a).is_none() && modelcheck::guess_for(a, &c.clips).is_some());
            if guessable && ui.button("Guess from the clips' names").on_hover_text("Every animation without a clip takes the clip whose name says it: \"Walking\" for walk, \"Hit_Reaction\" for hurt…").clicked() {
                match ws.model_guess(id) {
                    Ok(mapped) => ws.set_status(if mapped.is_empty() { "No clip's name says what it is for".to_string() } else { format!("Mapped {}", mapped.join(", ")) }),
                    Err(e) => ws.set_status(e),
                }
            }
        });
        if c.clips.is_empty() {
            ui.weak(if c.rigged { "A file with clips for its skeleton can be added below (More clips), or another model's taken." } else { "Without a skeleton it stands still: pick one above, its animations come with it." });
            return;
        }
        let base: Vec<String> = BASE.iter().map(|a| a.to_string()).collect();
        let others: Vec<String> = def.clips.iter().map(|m| m.anim.clone()).filter(|a| !BASE.contains(&a.as_str())).collect();
        let mut does: Vec<RowDoes> = Vec::new();
        self.rows(ui, ws, id, def, c, "base", &base, &mut does);
        // (What every figure plays is always in view; a long list of the others folds away.)
        if !others.is_empty() {
            egui::CollapsingHeader::new(format!("Its other animations ({})", others.len())).id_salt(("other animations", id)).default_open(others.len() <= 6).show(ui, |ui| {
                self.rows(ui, ws, id, def, c, "others", &others, &mut does);
            });
        }
        // One more animation: the kinds the game knows that it has none for yet.
        let free: Vec<&str> = EXTRAS.iter().copied().filter(|a| def.clip_of(a).is_none()).collect();
        if !free.is_empty() {
            egui::ComboBox::from_id_salt(("add animation", id)).selected_text("+ Animation").width(150.0).show_ui(ui, |ui| {
                for a in free {
                    if ui.selectable_label(false, anim_label(a)).on_hover_text(anim_help(a)).clicked() {
                        // (It starts with the clip its name suggests, else the first.)
                        let clip = modelcheck::guess_for(a, &c.clips).map(|g| g.clip).or_else(|| c.clips.first().map(|k| k.0.clone()));
                        does.push(RowDoes::Play(a.to_string(), clip));
                    }
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Add an animation"));
        }
        for d in does {
            let done = match d {
                RowDoes::Play(anim, clip) => ws.model_play(id, &anim, clip.as_deref()).map(|()| self.anim = if clip.is_some() { anim } else { "idle".into() }),
                RowDoes::Fps(anim, f) => ws.model_fps(id, &anim, f),
                RowDoes::AsMade(anim, on) => ws.model_as_made(id, &anim, on),
            };
            if let Err(e) = done {
                ws.set_status(e);
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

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

    struct State {
        ws: Workspace,
        stage: ModelStage,
        thumbs: crate::thumbs::Thumbs,
        id: String,
    }

    /// The example with a few of its models read (reading needs no graphics adapter).
    fn harness(tag: &str, id: &str, ids: &[&str]) -> (Harness<'static, State>, std::path::PathBuf) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch(&format!("modelshop-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        // (As a creator's own model comes: without the clips the example's models were given with these tools, so there is something to make.)
        for m in ws.project.db.models.iter_mut().filter(|m| ids.contains(&m.id.as_str())) {
            m.clips.retain(|c| !c.as_made);
            for made in m.clip_files.iter().filter(|f| f.ends_with("_made.glb")) {
                let _ = std::fs::remove_file(dir.join(made));
            }
            m.clip_files.retain(|f| !f.ends_with("_made.glb"));
        }
        ws.history_frame(None);
        let mut few = rustpg_engine::defs::Database { models: ws.project.db.models.iter().filter(|m| ids.contains(&m.id.as_str())).cloned().collect(), ..Default::default() };
        few.reindex();
        let project = &ws.project;
        ws.assets.models = rustpg_engine::render::model::Models::load(&few, &|rel| std::fs::read(project.path(rel)));
        let state = State { ws, stage: ModelStage::default(), thumbs: Default::default(), id: id.to_string() };
        let h = Harness::builder().with_size(egui::vec2(1100.0, 1700.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                let id = s.id.clone();
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, &id);
            },
            state,
        );
        (h, dir)
    }

    #[test]
    fn a_missing_animation_is_said_and_given_a_clip_from_the_list() {
        let (mut h, dir) = harness("clips", "hero", &["hero"]);
        h.run();
        // The hero lacks nothing; what every figure plays is listed with its clip.
        h.get_by_label("Nothing is wrong.");
        assert!(h.query_all_by_label_contains("clips in its files").next().is_some());
        // Being hurt plays nothing any more: said as the one thing to see to.
        h.state_mut().ws.model_play("hero", "hurt", None).unwrap();
        h.run();
        h.get_by_label("1 thing to see to");
        assert!(h.query_all_by_label_contains("no clip for the animation hurt").next().is_some());
        // The clip is picked from those its files hold.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "The clip of Hurt").click();
        h.run();
        h.get_by_label_contains("Running  ·").click();
        h.run();
        h.run();
        assert_eq!(h.state().ws.project.db.model("hero").unwrap().clip_of("hurt").map(|c| c.clip.as_str()), Some("Running"));
        h.get_by_label("Nothing is wrong.");
        assert_eq!(h.state().stage.anim, "hurt", "what was picked is what is shown played");
        // Taken away again, the names of the clips say which one it is: one click.
        h.state_mut().ws.model_play("hero", "hurt", None).unwrap();
        h.run();
        h.get_by_label("Guess from the clips' names").click();
        h.run();
        h.run();
        assert_eq!(h.state().ws.project.db.model("hero").unwrap().clip_of("hurt").map(|c| c.clip.as_str()), Some("Hit_Reaction"));
        h.get_by_label("Nothing is wrong.");
        // Each of these was a step of its own.
        assert!(h.state().ws.timeline.done.iter().any(|c| c.label.contains("hurt plays Running")), "{:?}", h.state().ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A clip saved on the hero is in the farmer's list of clips, who is drawn from the same file.
    #[test]
    fn a_clip_saved_on_the_hero_is_offered_on_the_farmer() {
        let (mut h, dir) = harness("same-file", "farmer", &["hero", "farmer"]);
        h.state_mut().ws.clip_new("hero", "salute").unwrap();
        h.state_mut().ws.clip_save("hero").unwrap();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "The clip of Hurt").click();
        h.run();
        // (It lies further down the list than what shows.)
        h.get_by_label_contains("salute  ·").click_accesskit();
        h.run();
        h.run();
        let played = h.state().ws.project.db.model("farmer").unwrap().clip_of("hurt").cloned().unwrap();
        assert!(played.clip == "salute" && played.as_made, "{played:?}");
        assert!(h.state_mut().ws.clip_delete("hero", "salute").unwrap_err().contains("hurt of farmer"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Falling when defeated (`die`) is offered like the other animations: added from the list,
    /// it gets a clip (the first of its files) and is shown played.
    #[test]
    fn the_die_animation_is_offered_and_added_like_the_others() {
        let (mut h, dir) = harness("die", "hero", &["hero"]);
        // The kit's hero comes with a die clip: taken away, it is a model that lacks one.
        h.state_mut().ws.project.db.models.iter_mut().find(|m| m.id == "hero").unwrap().clips.retain(|c| c.anim != "die");
        h.run();
        assert!(h.state().ws.project.db.model("hero").unwrap().clip_of("die").is_none(), "the hero has no die clip");
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Add an animation").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Die").click();
        h.run();
        h.run();
        assert!(h.state().ws.project.db.model("hero").unwrap().clip_of("die").is_some(), "die plays a clip now");
        assert_eq!(h.state().stage.anim, "die", "and is shown played");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_model_without_a_skeleton_is_offered_the_rig_templates() {
        // A creature of the example that stands on the four-legged template's skeleton.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let example = rustpg_engine::project::Project::load(&root.join("example_project")).unwrap();
        let id = example.db.models.iter().find(|m| m.rig.as_ref().is_some_and(|r| r.template == "rig_quadruped")).expect("a four-legged creature").id.clone();
        let (mut h, dir) = harness("rig", &id, &[&id, "rig_quadruped", "rig_bird"]);
        h.run();
        h.get_by_label("Nothing is wrong.");
        h.get_by_label("Turn it");
        // Without the template: no skeleton, nothing to play, and the editor says what to do.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Skeleton").click();
        h.run();
        h.get_by_label("none: it stands still").click();
        h.run();
        assert!(h.state().ws.project.db.model(&id).unwrap().rig.is_none());
        // (Here nothing reads the model again: the editor with a graphics adapter does.)
        let few = {
            let ws = &h.state().ws;
            let mut few = rustpg_engine::defs::Database { models: ws.project.db.models.iter().filter(|m| [id.as_str(), "rig_quadruped", "rig_bird"].contains(&m.id.as_str())).cloned().collect(), ..Default::default() };
            few.reindex();
            let root = ws.project.root.clone();
            rustpg_engine::render::model::Models::load(&few, &|rel| std::fs::read(root.join(rel)))
        };
        h.state_mut().ws.assets.models = few;
        h.run();
        h.get_by_label("4 things to see to");
        assert!(h.query_all_by_label_contains("pick one above").next().is_some());
        // The templates are offered by name.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Skeleton").click();
        h.run();
        let offered = h.state().ws.rig_templates();
        let name = offered.iter().find(|t| t.0 == "rig_bird").expect("the bird template is offered").1.clone();
        h.get_by_label(name.as_str()).click();
        h.run();
        assert_eq!(h.state().ws.project.db.model(&id).unwrap().rig.as_ref().map(|r| r.template.as_str()), Some("rig_bird"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_joint_of_the_rig_template_is_moved_by_numbers_and_reset() {
        let (mut h, dir) = harness("joints", "dog", &["dog", "rig_quadruped"]);
        let moved = h.state().ws.project.db.model("dog").unwrap().rig.as_ref().unwrap().joints.len();
        assert!(moved > 2);
        h.run();
        // Under the skeleton's row: its joints, how many moved.
        h.get_by_label(format!("Joints of the skeleton ({moved} moved)").as_str()).click();
        h.run();
        h.get_by_label("Head (moved)");
        // The head a tenth of the height up: one step.
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Head up").set_value_accesskit(0.1);
        h.run();
        h.run();
        let head = |h: &Harness<'static, State>| h.state().ws.project.db.model("dog").unwrap().rig.as_ref().unwrap().joints.iter().find(|j| j.joint == "Head").map(|j| j.offset[1]);
        assert_eq!(head(&h), Some(0.1));
        assert!(h.state().ws.timeline.done.iter().any(|c| c.label.contains("the joint Head moved")), "{:?}", h.state().ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        assert!(h.state().stage.status(&h.state().ws, "dog").contains(&format!(" joints={moved} ")));
        // Put back alone: no longer marked.
        h.get_by_label("Reset Head").click();
        h.run();
        h.run();
        assert_eq!(head(&h), None);
        h.get_by_label("Head");
        h.get_by_label(format!("Joints of the skeleton ({} moved)", moved - 1).as_str());
        // All of them: the line leaves the status.
        h.get_by_label("Reset all joints").click();
        h.run();
        h.run();
        assert!(h.state().ws.project.db.model("dog").unwrap().rig.as_ref().unwrap().joints.is_empty());
        h.get_by_label("Joints of the skeleton");
        assert!(!h.state().stage.status(&h.state().ws, "dog").contains("joints="));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn drag(h: &mut Harness<'static, State>, label: &str, by: egui::Vec2) {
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
    fn a_joint_is_dragged_on_the_skeleton_mirrored_and_a_colour_made_a_feature() {
        let (mut h, dir) = harness("drag-joints", "dog", &["dog", "rig_quadruped"]);
        h.run();
        let offset = |h: &Harness<'static, State>, joint: &str| h.state().ws.project.db.model("dog").unwrap().rig.as_ref().unwrap().joints.iter().find(|j| j.joint == joint).map_or([0.0; 3], |j| j.offset);
        // Seen from the side (from the front a dog's joints lie one behind the other), the head
        // dragged up: it moves up by what the drag is on the model; one step.
        h.get_by_label("Side").click();
        h.run();
        let was = offset(&h, "Head");
        drag(&mut h, "Joint Head", egui::vec2(0.0, -20.0));
        let now = offset(&h, "Head");
        assert!(now[1] > was[1] + 0.03 && (now[2] - was[2]).abs() < 0.011 && now[0] == was[0], "{was:?} -> {now:?}");
        let steps = h.state().ws.timeline.done.len();
        assert_eq!(steps, 1, "one drag, one step: {:?}", h.state().ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        assert!(h.state().stage.status(&h.state().ws, "dog").contains(" view=side "));
        // A drag to the right moves it to the front.
        drag(&mut h, "Joint Head", egui::vec2(20.0, 0.0));
        assert!(offset(&h, "Head")[2] > now[2] + 0.03);
        // A left leg moved, then mirrored to the right.
        let left = h.state().ws.rig_joints("dog").into_iter().find(|j| j.ends_with("_L")).unwrap();
        let right = editor_core::modelcheck::right_of(&left).unwrap();
        h.state_mut().ws.model_joint("dog", &left, Some([0.05, 0.02, 0.0])).unwrap();
        h.run();
        h.get_by_label("Mirror").click();
        h.run();
        h.run();
        assert_eq!(offset(&h, &right), [-0.05, 0.02, 0.0]);
        // The dog's first colour picked: made a feature of its own.
        h.get_by_label_contains("Colours on the model").click();
        h.run();
        let first = { use egui_kittest::kittest::NodeT; h.query_all_by_label_contains("Colour #").next().expect("its texture's colours").accesskit_node().label().unwrap().to_string() };
        h.get_by_label(first.as_str()).click();
        h.run();
        let colour = h.state().stage.colour.expect("picked");
        assert!(h.state().stage.status(&h.state().ws, "dog").contains(&format!(" colour={}", hex(colour))));
        let name = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "The new colour feature's name");
        name.focus();
        name.type_text("Collar");
        h.run();
        h.get_by_label("Make it a feature").click();
        h.run();
        h.run();
        let f = h.state().ws.project.db.model("dog").unwrap().features.iter().find(|f| f.name == "collar").cloned().expect("a feature");
        assert_eq!(f.shades, vec![colour]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn where_the_blow_lands_is_dragged_and_put_back() {
        let (mut h, dir) = harness("hits", "hero", &["hero"]);
        h.run();
        let hit = |h: &Harness<'static, State>| h.state().ws.project.db.model("hero").unwrap().clip_of("attack").unwrap().hit;
        assert_eq!(hit(&h), None);
        let strip = h.get_by_label("Where the blow of Attack lands").rect();
        let at = egui::pos2(strip.left() + strip.width() * 0.7, strip.center().y);
        h.hover_at(at);
        h.run();
        h.drag_at(at);
        h.run();
        h.drop_at(at);
        h.run();
        h.run();
        let now = hit(&h).expect("set");
        assert!((now - 0.7).abs() < 0.02, "{now}");
        assert!(h.state().stage.status(&h.state().ws, "hero").contains(&format!("attack@{now:.2}")));
        h.query_all_by_label("Usual").next().unwrap().click();
        h.run();
        h.run();
        assert_eq!(hit(&h), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_animation_is_taken_from_a_model_with_the_same_skeleton() {
        let (mut h, dir) = harness("share", "heroine", &["heroine", "hero"]);
        // The heroine has lost her blow.
        h.state_mut().ws.model_play("heroine", "attack", None).unwrap();
        h.run();
        h.get_by_label("1 thing to see to");
        h.get_by_label("Take clips from another model…").click();
        h.run();
        // The models with a skeleton of their own and animations are offered; the hero is picked,
        // all of his animations ticked.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "From").click();
        h.run();
        assert!(h.query_all_by_label("Rig template: four legs").next().is_some(), "a rig template has a skeleton of its own");
        h.query_all_by_label("Slim").next().unwrap().click();
        h.run();
        let share = h.state().stage.share.clone().unwrap();
        assert_eq!(share.source, "hero");
        assert!(share.ticks.len() >= 4 && share.ticks.values().all(|t| *t), "{share:?}");
        // Only the blow: the rest are unticked.
        h.get_by_label("Replace the ones it has");
        for anim in share.ticks.keys().filter(|a| *a != "attack") {
            h.get_by_role_and_label(egui::accesskit::Role::CheckBox, anim_label(anim).as_str()).click();
        }
        h.run();
        h.get_by_label("Take them").click();
        h.run();
        let s = h.state();
        assert!(s.stage.share.is_none(), "taken: the choice closes");
        assert_eq!(s.stage.said, "heroine plays hero's attack");
        assert_eq!(s.ws.project.db.model("heroine").unwrap().clip_of("attack").map(|c| c.clip.as_str()), s.ws.project.db.model("hero").unwrap().clip_of("attack").map(|c| c.clip.as_str()));
        // Written at once, with the file.
        let disk = rustpg_engine::project::Project::load(&dir).unwrap();
        assert!(disk.db.model("heroine").unwrap().clip_of("attack").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The 3D view without a graphics device: its controls are there, the skeleton is drawn and
    /// picked, a clip is chosen, played and stopped at a time.
    #[test]
    fn the_model_is_turned_a_bone_picked_and_a_clip_stopped_at_a_time() {
        let (mut h, dir) = harness("round", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        assert!(status(&h).ends_with(" seen=-45,30x1 bone=- clip=- at=0.00/0.00 paused loop"), "{}", status(&h));
        // Dragged to the right and down: its front goes to the right, seen from higher up.
        drag(&mut h, "The model in 3D", egui::vec2(60.0, 40.0));
        let o = h.state().stage.round.orbit;
        assert!(o.yaw > -40.0 && o.elevation > 35.0, "{o:?}");
        assert_eq!(h.state().stage.round.bone, None, "a drag picks nothing");
        // The wheel over it zooms.
        h.hover_at(h.get_by_label("The model in 3D").rect().center());
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, 100.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() });
        h.run();
        assert!(h.state().stage.round.orbit.zoom > 1.1);
        h.get_by_label("As the game sees it").click();
        h.run();
        assert_eq!(h.state().stage.round.orbit, rustpg_engine::render::model::Orbit::default());
        // Dragged with the right button the model goes with the pointer, unturned; the picked bone centred is in the middle.
        let (view, head) = (h.state().stage.round.orbit, h.state().stage.round.place_of("Head").unwrap());
        let middle = h.get_by_label("The model in 3D").rect().center();
        let button = |h: &mut Harness<'static, State>, pos: egui::Pos2, pressed: bool| {
            h.hover_at(pos);
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
            h.run();
        };
        button(&mut h, middle, true);
        for k in 1..=4 {
            h.hover_at(middle + egui::vec2(10.0, 5.0) * k as f32);
            h.run();
        }
        button(&mut h, middle + egui::vec2(40.0, 20.0), false);
        let o = h.state().stage.round.orbit;
        assert!(o.yaw == view.yaw && o.elevation == view.elevation && status(&h).contains(" seen=-45,30x1 pan=-"), "{}", status(&h));
        assert!((h.state().stage.round.place_of("Head").unwrap() - head - egui::vec2(40.0, 20.0)).length() < 1.0);
        h.state_mut().stage.round.bone = Some("RightHand".into());
        h.run();
        h.get_by_label("Centre on the bone").click();
        h.run();
        h.run();
        assert!((h.state().stage.round.place_of("RightHand").unwrap() - middle).length() < 0.5);
        h.state_mut().stage.round.bone = None;
        h.get_by_label("As the game sees it").click();
        h.run();
        h.run();
        assert_eq!(h.state().stage.round.place_of("Head"), Some(head));
        // A clip by its name, also one no animation plays; the strip clicked in its middle.
        let clips = h.state().ws.model_checked("hero").clips;
        let (name, secs) = clips.iter().find(|c| c.0 == "Running").cloned().unwrap();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "The clip shown").click();
        h.run();
        h.get_by_label(format!("{name} ({secs:.2} s)").as_str()).click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Slider, "The clip's time").click();
        h.run();
        let at = h.state().stage.round.time;
        assert!((at - secs / 2.0).abs() < secs * 0.1, "{at} of {secs}");
        // A bone clicked where it is drawn in that pose: named, and kept as the clip plays on.
        let hand = h.state().stage.round.place_of("LeftHand").expect("the hero's hand is drawn");
        h.hover_at(hand);
        h.run();
        h.drag_at(hand);
        h.run();
        h.drop_at(hand);
        h.run();
        assert_eq!(h.state().stage.round.bone.as_deref(), Some("LeftHand"));
        h.get_by_label("Bone: LeftHand");
        h.get_by_label("Play the clip").click();
        h.run_steps(5);
        let s = h.state();
        assert!(s.stage.round.playing && s.stage.round.time != at && s.stage.round.place_of("LeftHand") != Some(hand));
        h.get_by_label("Pause the clip").click();
        h.run();
        h.run();
        let kept = h.state().stage.round.time;
        h.run_steps(3);
        assert_eq!(h.state().stage.round.time, kept);
        assert_eq!(h.state().stage.round.bone.as_deref(), Some("LeftHand"));
        // Without Loop it stops at the clip's end.
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Loop").click();
        h.run();
        h.state_mut().stage.round.time = secs - 0.02;
        h.get_by_label("Play the clip").click();
        h.run_steps(10);
        assert!(!h.state().stage.round.playing && h.state().stage.round.time == secs);
        // The same by the script's words; what isn't there is said.
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            s.stage.word(&mut s.ws, "hero", &args)
        };
        for line in ["turn 200 -20", "zoom 2", "bone Head", "clip Running", "time 0.1", "loop on"] {
            word(&mut h, line).unwrap();
        }
        h.run();
        assert!(status(&h).ends_with(&format!(" seen=-160,-20x2 bone=Head clip=Running at=0.10/{secs:.2} paused loop")), "{}", status(&h));
        assert!(word(&mut h, "bone Tail").is_err() && word(&mut h, "clip Nothing").is_err() && word(&mut h, "turn east").is_err());
        word(&mut h, "turn game").unwrap();
        word(&mut h, "clip -").unwrap();
        assert!(word(&mut h, "play").is_err(), "the rest pose doesn't play");
        // Nothing of it changes the project.
        assert!(h.state().ws.timeline.done.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A clip made in the window without a graphics device: named and begun, a bone posed by its numbers and by the ring round it,
    /// keyed with *Key*, its key on the strip clicked, dragged and removed; saved, mapped, undone, and closed.
    #[test]
    fn a_clip_is_made_by_keys_on_the_strip_and_saved() {
        let (mut h, dir) = harness("keys", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let key = |h: &Harness<'static, State>, bone: &str, at: &str| h.query_by_label(format!("Key of {bone} at {at} s").as_str()).is_some();
        // Nothing is begun without a name.
        h.get_by_label("New clip").click();
        h.run();
        assert!(h.state().ws.made.edits.is_empty());
        h.get_by_label("Its name").click();
        h.run();
        h.get_by_label("Its name").type_text("salute");
        h.run();
        h.get_by_label("New clip").click();
        h.run();
        h.run();
        assert!(status(&h).contains(" clip=salute at=0.00/1.00 ") && status(&h).contains(" edit=salute ") && status(&h).ends_with(" unsaved"), "{}", status(&h));
        h.get_by_label("not saved");
        assert!(h.state().ws.clips_unsaved() && key(&h, "Hips", "0.00"));
        // The bone by its row, the moment on the strip, a number typed: posed, then keyed.
        h.get_by_label("Row of LeftArm").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Slider, "The clip's time").click();
        h.run();
        assert_eq!((h.state().stage.round.bone.as_deref(), h.state().stage.round.time), (Some("LeftArm"), 0.5));
        h.get_by_label("between its keys");
        let hand = h.state().stage.round.place_of("LeftForeArm").unwrap();
        // (A number is typed into the field a click opens.)
        h.get_by_label("Turn X").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get_by_label("Turn X").type_text("-60");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        let now = |h: &Harness<'static, State>| h.state().ws.clip_bone("hero", "LeftArm", h.state().stage.round.time).unwrap();
        assert!((now(&h).turned[0] + 60.0).abs() < 0.1 && now(&h).draft && !key(&h, "LeftArm", "0.50"), "{:?}", now(&h));
        assert!(status(&h).ends_with(" posed=LeftArm@0.50"), "{}", status(&h));
        assert_ne!(h.state().stage.round.place_of("LeftForeArm"), Some(hand), "the picture follows");
        h.get_by_label("Key").click();
        h.run();
        assert!(now(&h).key && !now(&h).draft && key(&h, "LeftArm", "0.50"));
        // The gimbal's ring about X dragged turns the bone, not the view.
        let (view, was) = (h.state().stage.round.orbit, now(&h).turned);
        drag(&mut h, "Turn about X", egui::vec2(12.0, 30.0));
        let is = now(&h).turned;
        assert!(h.state().stage.round.orbit == view && now(&h).draft && (is[0] - was[0]).abs() > 5.0, "{is:?} was {was:?}");
        // *Remove key* takes the pose and the key away; the key at the start stays.
        h.get_by_label("Remove key").click();
        h.run();
        assert!(!key(&h, "LeftArm", "0.50") && key(&h, "LeftArm", "0.00") && h.state().ws.made.edits["hero"].not_keyed(h.state().ws.assets.models.model("hero").unwrap()).is_none());
        // The start's key clicked, then dragged to the strip's middle.
        h.get_by_label("Key of LeftArm at 0.00 s").click();
        h.run();
        assert_eq!(h.state().stage.round.time, 0.0);
        h.get_by_label("a key is here");
        let by = h.get_by_role_and_label(egui::accesskit::Role::Slider, "The clip's time").rect().center().x - h.get_by_label("Key of LeftArm at 0.00 s").rect().center().x;
        drag(&mut h, "Key of LeftArm at 0.00 s", egui::vec2(by, 0.0));
        assert!(key(&h, "LeftArm", "0.50") && !key(&h, "LeftArm", "0.00"), "{}", h.state().stage.round.said);
        assert_eq!(h.state().stage.round.time, 0.5);
        // The hips move, an arm too; a hand is put in a place.
        h.get_by_label("Row of Hips").click();
        h.run();
        h.get_by_label("Move Y");
        // The words: as the controls.
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            r
        };
        for line in ["length 2", "clipfps 24", "time 1.5", "move 0 -0.1 0", "bone LeftForeArm", "pose 0 0 70", "key", "movekey 1.5 1.75", "keyat 1.75"] {
            word(&mut h, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        assert!(status(&h).contains("/2.00 ") && status(&h).contains(" fps=24 "), "{}", status(&h));
        assert!(word(&mut h, "length 1").unwrap_err().contains("last key"));
        assert!(word(&mut h, "editclip Running").is_err() && word(&mut h, "plays idle").unwrap_err().contains("save salute first"));
        assert!(h.state().ws.timeline.done.is_empty(), "nothing of it changes the project before it is saved");
        // A bone picked further down the skeleton: its row comes into view.
        assert!(h.query_by_label("Row of RightFoot").is_none());
        word(&mut h, "bone RightFoot").unwrap();
        h.run();
        h.get_by_label("Row of RightFoot");
        // Saved, mapped, undone.
        h.get_by_label("Save clip").click();
        h.run();
        h.run();
        let file = dir.join("models/human_m_made.glb");
        assert!(file.is_file() && !h.state().ws.clips_unsaved() && status(&h).ends_with(" saved"), "{}", h.state().stage.round.said);
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "The animation it plays as").click();
        h.run();
        // (The list's entry; the animations beside the view have a *Read* too. It lies further down the list.)
        h.query_all_by_label("Read").last().unwrap().click_accesskit();
        h.run();
        assert_eq!(h.state().ws.clip_played_by("hero", "salute"), ["read"]);
        word(&mut h, "clip Running").unwrap();
        h.get_by_label("salute is being edited.");
        h.get_by_label("Show it").click();
        h.run();
        h.get_by_label("Close clip").click();
        h.run();
        assert!(h.state().ws.made.edits.is_empty());
        h.get_by_label("Edit clip");
        assert!(word(&mut h, "deleteclip salute").unwrap_err().contains("played by read"));
        // Kept as it was made: a box in the animation's row, the word does the same; one that the game never turns has none.
        h.get_by_label_contains("Its other animations").click();
        h.run_steps(20);
        let kept = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero").contains(" kept=[read] ");
        assert!(kept(&h) && h.query_by_label("Keep as made: Hurt").is_some(), "a bought clip that is turned has the box too");
        h.get_by_label("Keep as made: Read").click();
        h.run();
        h.run();
        assert!(!kept(&h) && !h.state().ws.project.db.model("hero").unwrap().clip_of("read").unwrap().as_made);
        word(&mut h, "asmade read on").unwrap();
        assert!(kept(&h) && word(&mut h, "asmade read maybe").is_err());
        h.state_mut().ws.undo().unwrap();
        h.state_mut().ws.undo().unwrap();
        assert!(kept(&h));
        h.state_mut().ws.undo().unwrap();
        h.state_mut().ws.undo().unwrap();
        h.run();
        h.run();
        assert!(!file.exists() && h.state().stage.round.clip.is_none(), "the clip is gone with its file: at rest");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Holds* lists the items with a model and puts one in its hand; *Apply to all keys* gives a pose to every key the bone has.
    #[test]
    fn an_item_is_held_and_a_pose_given_to_every_key() {
        let (mut h, dir) = harness("holds", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            r
        };
        let name = h.state().ws.project.db.item("crossbow").unwrap().name.clone();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Holds").click();
        h.run();
        h.query_all_by_label(name.as_str()).last().expect("listed by its name").click_accesskit();
        h.run();
        assert!(status(&h).contains(" holds=crossbow"), "{}", status(&h));
        let none = h.state().ws.project.db.items.iter().find(|i| i.model.is_none()).map(|i| i.id.clone());
        assert!(word(&mut h, "holds nothing_like_it").unwrap_err().contains("no item"));
        if let Some(none) = none {
            assert!(word(&mut h, &format!("holds {none}")).unwrap_err().contains("no 3D model"));
        }
        // A pose laid over a clip of many keys.
        for line in ["clip Walking", "copyclip stroll", "time 0.3", "bone Head"] {
            word(&mut h, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        let keys = |h: &Harness<'static, State>| h.state().ws.made.edits["hero"].clip.tracks.iter().map(|t| t.times.len()).sum::<usize>();
        let turned = |h: &Harness<'static, State>, at: f32| h.state().ws.clip_bone("hero", "Head", at).unwrap().turned;
        let (had, before) = (keys(&h), turned(&h, 0.7));
        h.get_by_label("Apply to all keys").click();
        h.run();
        assert!(h.state().ws.made.edits["hero"].steps().0 == 0, "nothing is posed yet");
        word(&mut h, "pose 0 35 0").unwrap();
        h.get_by_label("Apply to all keys").click();
        h.run();
        assert!(h.state().stage.round.said.starts_with("Head changed through the whole clip"), "{}", h.state().stage.round.said);
        assert!(keys(&h) == had && turned(&h, 0.7) != before && (turned(&h, 0.3)[1] - 35.0).abs() < 0.5, "{:?}", turned(&h, 0.3));
        word(&mut h, "undo").unwrap();
        word(&mut h, "keyall").unwrap();
        assert!(word(&mut h, "keyall").unwrap_err().contains("nothing is posed"));
        word(&mut h, "holds -").unwrap();
        assert!(!status(&h).contains("holds="));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The gimbal on a picked bone while its clip is edited: six handles by name, each a drag about or along one axis and one step of the clip, however
    /// near or far the view; Shift goes finely, Ctrl in steps; the axes of the bone or of its parent; the words do the same. A click on a handle picks no
    /// other bone, a drag beside them turns the view. (How it looks is seen in the window only.)
    #[test]
    fn a_bone_is_turned_and_moved_by_the_gimbal() {
        let (mut h, dir) = harness("gimbal", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            h.run();
            r
        };
        let names: Vec<String> = editor_core::gimbal::Handle::all().map(|a| a.name()).collect();
        word(&mut h, "bone RightForeArm").unwrap();
        assert!(names.iter().all(|n| h.query_by_label(n).is_none()), "only while a clip is edited");
        for line in ["newclip wave", "time 0.5", "turn 30 20", "pose 0 0 0", "key"] {
            word(&mut h, line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        let now = |h: &Harness<'static, State>| h.state().ws.clip_bone("hero", h.state().stage.round.bone.as_deref().unwrap(), 0.5).unwrap();
        let steps = |h: &Harness<'static, State>| h.state().ws.made.edits["hero"].steps().0;
        let undo = |h: &mut Harness<'static, State>| {
            h.get_by_label("Undo in the clip").click();
            h.run();
            h.run();
        };
        let view = h.state().stage.round.orbit;
        for (k, name) in names.iter().enumerate() {
            // (An arrow towards the middle, a ring along itself.)
            let c = h.state().stage.round.place_of("RightForeArm").unwrap();
            let from = h.get_by_label(name).rect().center();
            let way = if k < 3 {
                (c - from).normalized() * 20.0
            } else {
                let ring: Vec<egui::Pos2> = h.state().stage.round.gimbal.unwrap().ring(k - 3).iter().map(|(p, _)| egui::pos2(p.x, p.y)).collect();
                let i = (0..ring.len()).min_by(|a, b| ring[*a].distance(from).total_cmp(&ring[*b].distance(from))).unwrap();
                ring[(i + 5) % (ring.len() - 1)] - from
            };
            let (had, before) = (steps(&h), now(&h));
            drag(&mut h, name, way);
            let after = now(&h);
            assert!(steps(&h) == had + 1 && after.draft && h.state().stage.round.orbit == view, "{name}: {}", status(&h));
            if k < 3 {
                assert!(after.turned == before.turned && after.moved != before.moved, "{name}: {after:?}");
            } else {
                let turned: Vec<bool> = (0..3).map(|i| (after.turned[i] - before.turned[i]).abs() > 1.0).collect();
                assert!(turned == [k == 3, k == 4, k == 5] && after.moved == before.moved, "{name}: {after:?}");
            }
            undo(&mut h);
            assert_eq!(now(&h), before, "{name} taken back");
        }
        // The same drag with Shift: a tenth; with Ctrl: whole steps; zoomed in, it turns as far (the ring is as large).
        let pull = |h: &mut Harness<'static, State>, keys: egui::Modifiers| {
            let from = h.get_by_label("Turn about X").rect().center();
            let to = from + egui::vec2(10.0, 24.0);
            h.hover_at(from);
            h.run();
            h.drag_at(from);
            h.event(egui::Event::ModifiersChanged(keys));
            h.run();
            let mut before = String::new();
            for k in 1..=6 {
                h.hover_at(from + (to - from) * k as f32 / 6.0);
                h.run();
                before = status(h);
            }
            h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            h.drop_at(to);
            h.run();
            assert!(before.contains(" held=turn:x:") && !status(h).contains(" held="), "{before}");
            let x = now(h).turned[0];
            if now(h).draft {
                undo(h);
            }
            x
        };
        let (plain, fine, steady) = (pull(&mut h, egui::Modifiers::NONE), pull(&mut h, egui::Modifiers::SHIFT), pull(&mut h, egui::Modifiers::CTRL));
        assert!(plain.abs() > 10.0 && (plain / fine - 10.0).abs() < 0.6, "{plain} and finely {fine}");
        assert!(steady != 0.0 && (steady / 15.0 - (steady / 15.0).round()).abs() < 1e-3 && (steady - plain).abs() < 7.6, "{plain} in steps {steady}");
        word(&mut h, "centre").unwrap();
        word(&mut h, "zoom 6").unwrap();
        let near = pull(&mut h, egui::Modifiers::NONE);
        assert!((near - plain).abs() < 1.0, "{near} zoomed in, {plain} before");
        word(&mut h, "zoom 1").unwrap();
        // A click on a handle picks nothing else; one drag beside them turns the view.
        let at = h.get_by_label("Turn about Z").rect().center();
        h.hover_at(at);
        h.run();
        h.drag_at(at);
        h.drop_at(at);
        h.run();
        assert_eq!(h.state().stage.round.bone.as_deref(), Some("RightForeArm"));
        assert!(!status(&h).contains("posed="));
        // By the words, in either axes; the switch.
        word(&mut h, "gimbal turn y 40").unwrap();
        assert!(status(&h).contains(" axes=local turned=0.0,40.0,0.0 moved=0.000,0.000,0.000 "), "{}", status(&h));
        word(&mut h, "gimbal turn x 30").unwrap();
        let local = now(&h).turned;
        undo(&mut h);
        h.get_by_label("Its parent's axes").click();
        h.run();
        word(&mut h, "gimbal turn x 30").unwrap();
        assert!(status(&h).contains(" axes=parent ") && now(&h).turned != local, "{}", status(&h));
        word(&mut h, "axes local").unwrap();
        word(&mut h, "gimbal move y 0.05").unwrap();
        assert!(h.state().stage.round.said.contains("Y +0.050 of its height") && (now(&h).moved.iter().map(|v| v * v).sum::<f32>().sqrt() - 0.05).abs() < 1e-3);
        assert!(word(&mut h, "gimbal turn w 3").is_err() && word(&mut h, "gimbal move x").is_err() && word(&mut h, "axes model").is_err());
        // A hand has its square and the gimbal; an arrow takes the arm along.
        word(&mut h, "bone RightHand").unwrap();
        assert!(h.query_by_label("Drag RightHand").is_some() && names.iter().filter(|n| h.query_by_label(n).is_some()).count() >= 5);
        word(&mut h, "gimbal move y -0.1").unwrap();
        assert!(status(&h).contains(" posed=RightForeArm,RightArm@") || status(&h).contains(" posed=RightArm,RightForeArm@"), "{}", status(&h));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A helmet on its bone: seen on the first figure it fits with the gimbal on its head, an arrow and a ring dragged (each drag one step of the
    /// history), numbers typed, sized, one figure given its own, put back; the words and the status.
    #[test]
    fn a_piece_is_fitted_on_its_bone_for_every_figure_or_for_one() {
        let helm = "human_m_helmet";
        let (mut h, dir) = harness("fit", helm, &["hero", "hero_strong", helm]);
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, helm);
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, helm, &args);
            h.run();
            h.run();
            r
        };
        let fits = |h: &Harness<'static, State>| h.state().ws.project.db.model(helm).unwrap().part.as_ref().unwrap().fitted.clone();
        let undo = |h: &mut Harness<'static, State>| {
            h.state_mut().ws.run_line("edit.undo").unwrap();
            h.run();
            h.run();
        };
        word(&mut h, "fit body hero").unwrap();
        assert!(status(&h).contains(" on=hero fit=none by=Head moved=0.000,0.000,0.000 turned=0.0,0.0,0.0 size=1"), "{}", status(&h));
        // Nothing of the clips' making is offered for a piece; the gimbal is there without a clip edited.
        assert!(h.query_by_label("New clip").is_none() && h.query_by_label("Reset the fit").is_some());
        word(&mut h, "turn 30 15").unwrap();
        let view = h.state().stage.round.orbit;
        let centre = |h: &Harness<'static, State>| h.state().stage.round.gimbal.unwrap().middle;
        // An arrow: along that axis alone, the gimbal goes with the piece; one step.
        let (was, from) = (centre(&h), h.get_by_label("Move along Y").rect().center());
        let way = (from - egui::pos2(was.x, was.y)).normalized() * 24.0;
        drag(&mut h, "Move along Y", way);
        let f = fits(&h);
        assert!(f.len() == 1 && f[0].body.is_empty() && f[0].bone == "Head" && f[0].offset[1] > 0.01 && f[0].offset[0] == 0.0 && f[0].offset[2] == 0.0 && f[0].turn == [0.0; 3], "{f:?}");
        assert!((centre(&h) - was - gfx::prelude::vec2(way.x, way.y)).length() < 4.0 && h.state().stage.round.orbit == view, "{:?} from {was:?} by {way:?}", centre(&h));
        undo(&mut h);
        assert!(fits(&h).is_empty() && (centre(&h) - was).length() < 0.1, "the whole drag was one step");
        // A ring turns it about that axis alone.
        let from = h.get_by_label("Turn about X").rect().center();
        let ring: Vec<egui::Pos2> = h.state().stage.round.gimbal.unwrap().ring(0).iter().map(|(p, _)| egui::pos2(p.x, p.y)).collect();
        let i = (0..ring.len()).min_by(|a, b| ring[*a].distance(from).total_cmp(&ring[*b].distance(from))).unwrap();
        drag(&mut h, "Turn about X", ring[(i + 5) % (ring.len() - 1)] - from);
        let f = fits(&h);
        assert!(f[0].turn[0].abs() > 3.0 && f[0].turn[1].abs() < 0.02 && f[0].turn[2].abs() < 0.02 && f[0].offset == [0.0; 3], "{f:?}");
        // Numbers typed.
        for (label, n) in [("Turn X", "0"), ("Move Y", "0.02"), ("Size of the piece", "1.1")] {
            h.get_by_label(label).click();
            h.run();
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.run();
            h.get_by_label(label).type_text(n);
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
            h.run();
        }
        assert!(status(&h).contains(" fit=every by=Head moved=0.000,0.020,0.000 turned=0.0,0.0,0.0 size=1.1"), "{}", status(&h));
        // Another figure has it too, until it is given its own.
        word(&mut h, "fit body hero_strong").unwrap();
        assert!(status(&h).contains(" on=hero_strong fit=every by=Head moved=0.000,0.020,0.000 "), "{}", status(&h));
        h.get_by_label("Fitted for this figure alone").click();
        h.run();
        h.run();
        word(&mut h, "fit turn y 10").unwrap();
        word(&mut h, "fit move z -0.01").unwrap();
        assert!(status(&h).contains(" on=hero_strong fit=own by=Head moved=0.000,0.020,-0.010 turned=0.0,10.0,0.0 size=1.1"), "{}", status(&h));
        word(&mut h, "gimbal turn y 5").unwrap();
        assert!(status(&h).contains(" turned=0.0,15.0,0.0 "), "{}", status(&h));
        word(&mut h, "fit body hero").unwrap();
        assert!(status(&h).contains(" on=hero fit=every by=Head moved=0.000,0.020,0.000 turned=0.0,0.0,0.0 size=1.1"), "{}", status(&h));
        h.get_by_label("1 other has its own");
        // *Reset*: of the one's own, then of every figure's.
        word(&mut h, "fit body hero_strong").unwrap();
        for left in [1, 0] {
            h.get_by_label("Reset the fit").click();
            h.run();
            h.run();
            assert_eq!(fits(&h).len(), left);
        }
        assert!(status(&h).contains(" fit=none "));
        // Said plainly: a body it doesn't fit, words that say nothing, a body's own tab.
        assert!(word(&mut h, "fit body wolf").unwrap_err().contains("doesn't fit wolf") && word(&mut h, "fit move w 1").is_err() && word(&mut h, "fit size 0").is_err());
        assert!(h.state().stage.round.said.contains("a size from 0.1 to 5") && fits(&h).is_empty(), "{}", h.state().stage.round.said);
        let s = h.state_mut();
        assert!(s.stage.word(&mut s.ws, "hero", &["fit".into(), "size".into(), "2".into()]).unwrap_err().contains("no piece"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The build of a figure: the two bars on the picked bone dragged by their names (each drag one step of the history, the view stays), numbers typed,
    /// the other side with it and alone, a changed bone picked from the list, put back, saved as a new build; the words and the status. While a clip is
    /// edited the bars are gone.
    #[test]
    fn a_figures_build_is_set_by_bars_and_numbers_and_saved() {
        let (mut h, dir) = harness("build", "hero", &["hero", "human_m_clothes"]);
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            h.run();
            r
        };
        let of = |h: &Harness<'static, State>, bone: &str| h.state().ws.build_now("hero", bone).map(|b| (b.width, b.depth)).unwrap();
        let click = |h: &mut Harness<'static, State>, label: &str| {
            h.get_by_label(label).click();
            h.run();
            h.run();
        };
        let undo = |h: &mut Harness<'static, State>| {
            h.state_mut().ws.run_line("edit.undo").unwrap();
            h.run();
            h.run();
        };
        let set = |h: &mut Harness<'static, State>, label: &str, text: &str| {
            h.get_by_label(label).click();
            h.run();
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.run();
            h.get_by_label(label).type_text(text);
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
            h.run();
        };
        h.run();
        assert!(status(&h).contains(" build=0 seen=") && h.query_by_label("Width of the bone").is_none() && h.get_by_label("Reset all").accesskit_node().is_disabled(), "{}", status(&h));
        word(&mut h, "turn 30 15").unwrap();
        word(&mut h, "bone LeftArm").unwrap();
        assert!(status(&h).contains(" build=0 width=1 depth=1 seen="), "{}", status(&h));
        h.get_by_label("RightArm too");
        // A bar's end goes with the pointer: a quarter further out is a quarter wider; both arms, one step.
        let view = h.state().stage.round.orbit;
        for (name, k) in [("Width of the bone", 0), ("Depth of the bone", 1)] {
            let from = h.get_by_label(name).rect().center();
            let c = h.state().stage.round.build.middle_of(k).unwrap();
            let out = from - c;
            drag(&mut h, name, out * ((out.length() - 14.0) * 0.25 / out.length()));
            let now = of(&h, "LeftArm");
            assert!(([now.0, now.1][k] - 1.25).abs() < 0.03 && [now.0, now.1][1 - k] == 1.0 && of(&h, "RightArm") == now, "{name}: {now:?}");
            assert!(h.state().stage.round.orbit == view && h.state().stage.round.bone.as_deref() == Some("LeftArm") && status(&h).contains(" build=2 "), "{}", status(&h));
            undo(&mut h);
            assert_eq!(of(&h, "LeftArm"), (1.0, 1.0), "the whole drag was one step");
        }
        // While it is held the status says so.
        let from = h.get_by_label("Width of the bone").rect().center();
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        h.hover_at(from + (from - h.state().stage.round.build.middle_of(0).unwrap()) * 0.3);
        h.run();
        assert!(status(&h).contains(" stretched=width:1."), "{}", status(&h));
        h.drop_at(from);
        h.run();
        h.run();
        assert!(!status(&h).contains(" stretched="));
        word(&mut h, "build reset all").unwrap();
        // Typed; the other side alone.
        set(&mut h, "Times the width", "1.2");
        assert_eq!((of(&h, "LeftArm"), of(&h, "RightArm")), ((1.2, 1.0), (1.2, 1.0)));
        click(&mut h, "Mirror to the other side");
        h.get_by_label("RightArm stays");
        set(&mut h, "Times the depth", "0.8");
        assert_eq!((of(&h, "LeftArm"), of(&h, "RightArm")), ((1.2, 0.8), (1.2, 1.0)));
        assert!(status(&h).contains(" build=2 width=1.2 depth=0.8 mirror=off seen="), "{}", status(&h));
        // The list picks a bone; this one is put back, then all of them.
        click(&mut h, "Changed bone RightArm");
        assert_eq!(h.state().stage.round.bone.as_deref(), Some("RightArm"));
        click(&mut h, "Reset the bone's proportions");
        assert_eq!((of(&h, "LeftArm"), of(&h, "RightArm")), ((1.2, 0.8), (1.0, 1.0)));
        click(&mut h, "Reset all");
        assert!(status(&h).contains(" build=0 "));
        undo(&mut h);
        assert!(status(&h).contains(" build=1 "));
        click(&mut h, "Mirror to the other side");
        // By the words, on a bone named or the picked one.
        word(&mut h, "build width Spine02 1.3").unwrap();
        assert!(status(&h).contains(" bone=Spine02 ") && status(&h).contains(" build=2 width=1.3 depth=1 seen="), "{}", status(&h));
        h.get_by_label("It has no other side");
        word(&mut h, "build depth 1.1").unwrap();
        assert_eq!(of(&h, "Spine02"), (1.3, 1.1));
        assert!(word(&mut h, "build depth 9").unwrap_err().contains("0.5 to 2") && word(&mut h, "build width Tail 1.2").is_err() && word(&mut h, "build wide 2").is_err() && word(&mut h, "build mirror maybe").is_err());
        // While a clip is edited the gimbal is on the bone instead.
        word(&mut h, "copyclip x").unwrap_err();
        word(&mut h, "newclip wave").unwrap();
        assert!(h.query_by_label("Width of the bone").is_none() && h.query_by_label("Reset all").is_none() && h.query_by_label("Turn about X").is_some());
        word(&mut h, "discardclip").unwrap();
        word(&mut h, "clip -").unwrap();
        assert!(h.query_by_label("Width of the bone").is_some() || h.query_by_label("Depth of the bone").is_some());
        // A build of its own, the id made from the name; the first is as it was, its clothes fit the new one.
        click(&mut h, "Save as a new build…");
        assert!(h.get_by_label("Save the build").accesskit_node().is_disabled());
        h.get_by_label("Name of the build").click();
        h.run();
        h.get_by_label("Name of the build").type_text("Stout");
        h.run();
        h.run();
        h.get_by_label("and leave Slim as it was (every bone as built)");
        click(&mut h, "Save the build");
        assert!(h.state().stage.round.said.starts_with("Stout (hero_stout) is a model of its own; ") && status(&h).contains(" build=0 ") && h.query_by_label("Save the build").is_none(), "{}", h.state().stage.round.said);
        let db = &h.state().ws.project.db;
        let m = db.model("hero_stout").unwrap();
        assert!(m.bone_scales.len() == 2 && m.name == "Stout" && m.playable && m.file == db.model("hero").unwrap().file && m.parts == db.model("hero").unwrap().parts);
        assert!(m.parts.iter().all(|p| db.model(p).unwrap().part.as_ref().unwrap().fits.iter().any(|f| f == "hero_stout")));
        assert!(db.races.iter().any(|r| r.bodies_male.iter().any(|b| b == "hero_stout")));
        undo(&mut h);
        assert!(h.state().ws.project.db.model("hero_stout").is_none() && status(&h).contains(" build=2 "), "one step");
        // Not offered in the character creator: no race lists it; what the first wears fits it all the same.
        click(&mut h, "Save as a new build…");
        click(&mut h, "Offer it in the character creator");
        assert!(status(&h).contains(" offer=off "), "{}", status(&h));
        h.get_by_label("Name of the build").click();
        h.run();
        h.get_by_label("Name of the build").type_text("Smith");
        h.run();
        h.run();
        click(&mut h, "Save the build");
        assert!(h.state().stage.round.said.contains("the character creator doesn't offer it"), "{}", h.state().stage.round.said);
        let db = &h.state().ws.project.db;
        assert!(!db.model("hero_smith").unwrap().playable && !db.races.iter().any(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| b == "hero_smith")));
        assert!(db.model("human_m_clothes").unwrap().part.as_ref().unwrap().fits.iter().any(|f| f == "hero_smith"));
        undo(&mut h);
        word(&mut h, "build offer on").unwrap();
        assert!(!status(&h).contains(" offer=") && word(&mut h, "build offer perhaps").is_err());
        word(&mut h, "build leave off").unwrap();
        word(&mut h, "build save hero_wide Wide one").unwrap();
        assert!(status(&h).contains(" build=2 ") && status(&h).contains(" leave=off seen=") && h.state().ws.project.db.model("hero_wide").unwrap().name == "Wide one");
        // A piece follows whoever wears it.
        let s = h.state_mut();
        let help = ["build".to_string(), "width".into(), "Spine".into(), "1.2".into()];
        assert!(s.stage.word(&mut s.ws, "human_m_clothes", &help).unwrap_err().contains("is a piece") && !s.stage.status(&s.ws, "human_m_clothes").contains(" build="));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Made by the figure kit*: on the kit's hero as built; then a clip, a helmet and the hips changed, each said and put back by its button, one step
    /// each; by the words; a body on the kit's file that the kit doesn't make has no such block.
    #[test]
    fn what_was_changed_on_a_kit_figure_is_said_and_put_back() {
        let (mut h, dir) = harness("kit", "hero", &["hero", "goliath", "human_m_helmet"]);
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            h.run();
            r
        };
        h.run();
        h.get_by_label("Made by the figure kit: as built");
        assert!(status(&h).contains(" kit=clips:0,played:0,fits:0,build:0 lacks="), "{}", status(&h));
        assert!(word(&mut h, "kit putback clips").is_err() && word(&mut h, "kit putback all").is_err());
        word(&mut h, "play sit Walking").unwrap();
        word(&mut h, "build width Hips 1.3").unwrap();
        h.state_mut().ws.fit_move("human_m_helmet", "hero", None, [0.0, 0.02, 0.0]).unwrap();
        h.run();
        h.run();
        assert!(status(&h).contains(" kit=clips:0,played:1,fits:1,build:1 "), "{}", status(&h));
        h.get_by_label("Made by the figure kit: changed by hand");
        h.get_by_label("No clip made in the editor; changed animations: sit");
        h.get_by_label("Proportions changed at 1 bone: Hips");
        for (part, left) in [("fits", "kit=clips:0,played:1,fits:0,build:1 "), ("build", "kit=clips:0,played:1,fits:0,build:0 ")] {
            h.get_by_label(&format!("Put back as built: {part}")).click();
            h.run();
            h.run();
            assert!(status(&h).contains(left) && h.query_by_label(&format!("Put back as built: {part}")).is_none(), "{}", status(&h));
        }
        h.state_mut().ws.run_line("edit.undo").unwrap();
        h.run();
        h.run();
        assert!(status(&h).contains("fits:0,build:1 "), "one step: {}", status(&h));
        word(&mut h, "kit").unwrap();
        word(&mut h, "kit putback build").unwrap();
        word(&mut h, "kit putback clips").unwrap();
        h.get_by_label("Made by the figure kit: as built");
        h.state_mut().id = "goliath".into();
        h.run();
        let s = h.state_mut();
        assert!(!s.stage.status(&s.ws, "goliath").contains("kit=") && s.stage.word(&mut s.ws, "goliath", &["kit".to_string()]).unwrap_err().contains("no model of the figure kit"));
        assert!(h.query_by_label_contains("Made by the figure kit").is_none() && h.query_by_label("Save as a new build…").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The square on a picked hand: dragged, the hand goes with the pointer and the arm follows, one step of the clip; the same by its three
    /// numbers. A bone that ends no limb has neither.
    #[test]
    fn a_hand_is_dragged_and_its_arm_follows() {
        let (mut h, dir) = harness("reach", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            r
        };
        word(&mut h, "bone RightHand").unwrap();
        assert!(h.query_by_label("Drag RightHand").is_none(), "only while a clip is edited");
        for line in ["newclip grab", "time 0.5", "turn 20 10", "bone RightForeArm"] {
            word(&mut h, line).unwrap();
        }
        assert!(h.query_by_label("Drag RightForeArm").is_none() && h.query_by_label("Place X").is_none() && !status(&h).contains(" reach="));
        assert!(word(&mut h, "reach 0 1 0").unwrap_err().contains("no end of a limb"));
        word(&mut h, "bone RightHand").unwrap();
        h.run();
        assert!(status(&h).contains(" reach="), "{}", status(&h));
        let at = |h: &Harness<'static, State>, bone: &str| h.state().stage.round.place_of(bone).unwrap();
        let (view, hand, elbow, shoulder) = (h.state().stage.round.orbit, at(&h, "RightHand"), at(&h, "RightForeArm"), at(&h, "RightArm"));
        let by = egui::vec2(-20.0, -45.0);
        drag(&mut h, "Drag RightHand", by);
        assert!((at(&h, "RightHand") - hand - by).length() < 1.5, "the hand is where the pointer let go: {:?} is not {:?}", at(&h, "RightHand"), hand + by);
        assert!((at(&h, "RightForeArm") - elbow).length() > 5.0 && (at(&h, "RightArm") - shoulder).length() < 0.1 && h.state().stage.round.orbit == view);
        assert!(status(&h).contains(" undo=1 redo=0 ") && status(&h).ends_with(" posed=RightArm,RightForeArm@0.50"), "{}", status(&h));
        h.get_by_label("not keyed yet");
        h.get_by_label("Undo in the clip").click();
        h.run();
        h.run();
        assert!((at(&h, "RightHand") - hand).length() < 0.1 && !status(&h).contains("posed="));
        // The three numbers, typed and by the word; one key for the arm.
        word(&mut h, "reach -0.2 0.9 0.15").unwrap();
        assert!(status(&h).contains(" reach=-0.20,0.90,0.15 "), "{}", h.state().stage.round.said);
        h.get_by_label("Place Y").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get_by_label("Place Y").type_text("0.8");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        assert!(status(&h).contains(" reach=-0.20,0.80,0.15 "), "{}", status(&h));
        h.get_by_label("Key").click();
        h.run();
        assert!(!status(&h).contains("posed="));
        for bone in ["RightArm", "RightForeArm", "RightHand"] {
            assert!(h.state().ws.clip_bone("hero", bone, 0.5).unwrap().key, "{bone}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A pose copied out of a clip that came with the model and pasted mirrored into a new one by the buttons; single changes undone
    /// with the keys while the pointer is over the view and by the buttons; the whole clip mirrored.
    #[test]
    fn a_pose_is_pasted_mirrored_and_undone_in_the_clip() {
        let (mut h, dir) = harness("poses", "hero", &["hero"]);
        h.run();
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let word = |h: &mut Harness<'static, State>, line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            let s = h.state_mut();
            let r = s.stage.word(&mut s.ws, "hero", &args);
            h.run();
            r
        };
        // Any clip shown is copied from, while none is edited too.
        for line in ["clip Running", "time 0.2"] {
            word(&mut h, line).unwrap();
        }
        assert!(h.query_by_label("Paste").is_none());
        h.get_by_label("Copy pose").click();
        h.run();
        h.get_by_label("Copied: of Running at 0.20 s");
        assert!(word(&mut h, "paste").unwrap_err().contains("isn't being edited"));
        word(&mut h, "newclip leap").unwrap();
        word(&mut h, "time 0.5").unwrap();
        assert!(status(&h).contains(" copied=Running@0.20 edit=leap ") && status(&h).contains(" undo=0 redo=0 unsaved"), "{}", status(&h));
        h.get_by_label("Paste").click();
        h.run();
        let bones = h.state().ws.assets.models.info("hero").unwrap().bones.len();
        assert!(status(&h).contains(&format!(" keys={} ", bones * 2)) && status(&h).contains(" undo=1 redo=0"), "{}", status(&h));
        let turned = |h: &Harness<'static, State>, bone: &str| h.state().ws.clip_bone("hero", bone, 0.5).unwrap().turned;
        let straight = turned(&h, "LeftLeg");
        h.get_by_label("Paste mirrored").click();
        h.run();
        assert_ne!(turned(&h, "LeftLeg"), straight);
        // The keys, over the view and elsewhere.
        let over = h.get_by_label("The model in 3D").rect().center();
        let press = |h: &mut Harness<'static, State>, modifiers: egui::Modifiers, key: egui::Key| {
            h.key_press_modifiers(modifiers, key);
            h.run();
        };
        h.hover_at(over);
        h.run();
        press(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        assert!(turned(&h, "LeftLeg") == straight && status(&h).contains(" undo=1 redo=1 "), "{}", status(&h));
        assert!(crate::pixeledit::has_pointer(&h.ctx), "the window leaves Ctrl+Z to it");
        press(&mut h, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        assert!(status(&h).contains(" undo=2 redo=0 "), "{}", status(&h));
        press(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        press(&mut h, egui::Modifiers::COMMAND, egui::Key::Y);
        assert!(status(&h).contains(" undo=2 redo=0 "), "{}", status(&h));
        h.hover_at(egui::pos2(-10.0, -10.0));
        h.run();
        h.run();
        press(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        assert!(status(&h).contains(" undo=2 redo=0 ") && !crate::pixeledit::has_pointer(&h.ctx), "elsewhere they are the project's");
        // The buttons; the whole clip mirrored is the pose as it was taken again.
        h.get_by_label("Mirror the clip").click();
        h.run();
        assert!(turned(&h, "LeftLeg").iter().zip(straight).all(|(a, b)| (a - b).abs() < 0.1), "{:?} {straight:?}", turned(&h, "LeftLeg"));
        for _ in 0..3 {
            h.get_by_label("Undo in the clip").click();
            h.run();
        }
        assert!(status(&h).contains(&format!(" keys={bones} ")) && status(&h).contains(" undo=0 redo=3 "), "{}", status(&h));
        h.get_by_label("Redo in the clip").click();
        h.run();
        assert!(status(&h).contains(" undo=1 redo=2 ") && word(&mut h, "undo").is_ok() && word(&mut h, "undo").is_err());
        // A number dragged is one step.
        h.get_by_label("Row of LeftArm").click();
        h.run();
        drag(&mut h, "Turn Z", egui::vec2(40.0, 0.0));
        assert!(status(&h).contains(" undo=1 redo=0 ") && status(&h).contains(" posed=LeftArm@0.50"), "{}", status(&h));
        assert!(h.state().ws.timeline.done.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What the model still lacks: a gap is listed with who asks for it and closed by *Make it* and a save, which one undo opens again; *Carry
    /// over…* opens the other models' clips at that animation. A prop's model and a piece have no such list.
    #[test]
    fn a_gap_is_listed_and_closed_by_making_the_clip() {
        let (mut h, dir) = harness("lacks", "hero", &["hero", "heroine"]);
        let lacks = |h: &Harness<'static, State>| {
            let s = h.state().stage.status(&h.state().ws, "hero");
            s.split(" lacks=").nth(1).and_then(|r| r.split(' ').next()).and_then(|n| n.parse::<usize>().ok()).unwrap_or_else(|| panic!("{s}"))
        };
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "hero");
        let usual = lacks(&h);
        h.state_mut().ws.model_play("hero", "die", None).unwrap();
        h.run();
        assert_eq!(lacks(&h), usual + 1);
        h.get_by_label_contains(&format!("What this model still lacks: {} of ", usual + 1));
        // Its files hold a clip that says it is this one; another way is taken.
        h.get_by_label("Use its clip: Die");
        h.get_by_label("Carry over: Die").click();
        h.run();
        h.run();
        // (The window of the clips carried over, for that animation; the heroine's skeleton is the same: her clips can be shared.)
        h.get_by_label("for Die: those that play it first");
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Clips of").click();
        h.run();
        h.get_by_label("Slim (heroine)").click_accesskit();
        h.run();
        assert!(status(&h).contains(" carry=heroine ") && status(&h).contains(" ticked=Dead:die "), "{}", status(&h));
        h.get_by_label("Share them instead");
        h.get_by_label("Close").click();
        h.run();
        h.get_by_label("Make it: Die").click();
        h.run();
        h.run();
        assert!(status(&h).contains(" clip=die ") && status(&h).contains(" edit=die ") && lacks(&h) == usual + 1, "{}", status(&h));
        h.get_by_label("Once it is saved, Die plays it.");
        h.get_by_label("Save clip").click();
        h.run();
        h.run();
        assert!(lacks(&h) == usual && h.query_by_label("Make it: Die").is_none(), "{}", status(&h));
        let def = h.state().ws.project.db.model("hero").unwrap().clip_of("die").cloned().unwrap();
        assert!(def.clip == "die" && def.as_made);
        // One step back the clip and what plays it are gone, two and the bought one is back.
        h.state_mut().ws.undo().unwrap();
        h.run();
        assert_eq!(lacks(&h), usual + 1);
        // Mapped from its files.
        h.get_by_label("Use its clip: Die").click();
        h.run();
        h.run();
        assert!(lacks(&h) == usual && h.state().ws.project.db.model("hero").unwrap().clip_of("die").unwrap().clip == "Dead");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Carry clips over* without a graphics device: the wolf's skeleton on the cow's, a row a bone; a pair changed by hand, kept with the
    /// project; a clip ticked with its animation and carried, one step of the history.
    #[test]
    fn a_clip_is_carried_over_through_the_table_of_bones() {
        let (mut h, dir) = harness("carry", "cow", &["cow", "wolf"]);
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "cow");
        h.run();
        h.get_by_label("Carry over: Attack").click();
        h.run();
        h.run();
        assert!(status(&h).contains(" carry=- for=attack "), "{}", status(&h));
        // The window is moved by its title, and stays there.
        // (The window has that name too: its top is where the title is.)
        let place = |h: &Harness<'static, State>| h.query_all_by_label("Carry clips over to Cow").next().unwrap().rect().center_top() + egui::vec2(0.0, 14.0);
        let title = place(&h);
        // (egui draws again for as long as a window is dragged: single steps.)
        for (k, down) in [(0.0, false), (0.0, true), (0.5, true), (1.0, true), (1.0, false)] {
            let at = title + egui::vec2(-30.0, 90.0) * k;
            h.hover_at(at);
            match (down, k) {
                (true, 0.0) => h.drag_at(at),
                (false, 1.0) => h.drop_at(at),
                _ => {}
            }
            h.run_steps(2);
        }
        h.run();
        let now = place(&h);
        assert!((now - title - egui::vec2(-30.0, 90.0)).length() < 2.0, "{title} became {now}");
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Clips of").click();
        h.run();
        h.query_all_by_label("Wolf").last().unwrap().click_accesskit();
        h.run();
        h.run();
        assert!(status(&h).contains(" ticked=wolf_attack:attack "), "{}", status(&h));
        h.get_by_label("This model in the clip");
        h.get_by_label("The other model in the clip");
        assert!(h.query_by_label("Share them instead").is_none(), "another skeleton");
        assert!(h.query_all_by_label("by shape").next().is_some() && h.query_all_by_label("same name").next().is_some());
        // The hips set by hand to the neck; the preview is of that map.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Partner of hips").click();
        h.run();
        h.get_by_label("neck2").click_accesskit();
        h.run();
        h.run();
        h.get_by_label("by hand");
        h.get_by_label("hips goes by neck2");
        assert_eq!(h.state().ws.bone_map("cow", "wolf").unwrap().of("hips"), Some("neck2"));
        assert!(std::fs::read_to_string(dir.join("editor/meta.ron")).unwrap().contains("bone_maps"));
        h.get_by_label("Guess again").click();
        h.run();
        h.run();
        assert_eq!(h.state().ws.bone_map("cow", "wolf").unwrap().of("hips"), Some("hips"));
        let lacks = h.state().ws.model_lacks("cow").unwrap().count();
        h.get_by_label("Carry over").click();
        h.run();
        h.run();
        let s = h.state();
        assert!(s.stage.carry.is_none() && s.stage.said.starts_with("Carried over from wolf: wolf_attack, played by attack"), "{}", s.stage.said);
        assert_eq!((s.ws.made_clips("cow"), s.ws.model_lacks("cow").unwrap().count()), (vec!["wolf_attack".to_string()], lacks - 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Carry clips over* from the asset library's cards and from a `.glb` picked with *Browse…*: neither model comes into the project.
    #[test]
    fn a_clip_is_carried_over_from_the_library_and_from_a_file() {
        let (mut h, dir) = harness("carry-from", "cow", &["cow"]);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // (The starter library as it is in the repository: never the machine's own.)
        h.state_mut().ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        let status = |h: &Harness<'static, State>| h.state().stage.status(&h.state().ws, "cow");
        let steps = |h: &mut Harness<'static, State>| (0..3).for_each(|_| { h.run(); });
        h.run();
        h.get_by_label("Carry over: Attack").click();
        steps(&mut h);
        assert!(status(&h).contains(" carry=- for=attack from=project "), "{}", status(&h));
        h.get_by_label("The library").click();
        steps(&mut h);
        assert!(status(&h).contains(" from=library listed="), "{}", status(&h));
        let find = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Find");
        find.focus();
        find.type_text("wolf");
        steps(&mut h);
        assert!(h.query_by_label("Cat").is_none(), "only what is called that");
        h.get_by_label("Wolf").click();
        steps(&mut h);
        assert!(status(&h).contains(" carry=library:wolf ") && status(&h).contains(" ticked=wolf_attack:attack "), "{}", status(&h));
        h.get_by_label("There: Wolf");
        h.get_by_label_contains("48 bones, ");
        assert!(h.query_by_label("Share them instead").is_none());
        // Back to the list and on to a file: a wrong one is said, the window stays.
        h.get_by_label("Another model").click();
        steps(&mut h);
        assert!(status(&h).contains(" from=library listed="), "{}", status(&h));
        h.get_by_label("A file…").click();
        steps(&mut h);
        let notes = dir.join("notes.glb");
        std::fs::write(&notes, "nothing").unwrap();
        crate::pick::answer_next(&notes);
        h.get_by_label("Browse…").click();
        steps(&mut h);
        h.get_by_label("notes.glb is no .glb file (a glTF model or its animations in one file)");
        let file = dir.join("downloaded wolf.glb");
        std::fs::copy(root.join("assets/starter_library/models/wolf_clips.glb"), &file).unwrap();
        crate::pick::answer_next(&file);
        h.get_by_label("Browse…").click();
        steps(&mut h);
        assert!(status(&h).contains(" carry=file:downloaded wolf.glb:48 ") && status(&h).contains(" ticked=wolf_attack:attack "), "{}", status(&h));
        h.get_by_label("There: downloaded wolf.glb");
        assert!(h.query_all_by_label_contains("Attack by its name").next().is_some());
        let models = h.state().ws.project.db.models.len();
        h.get_by_label("Carry over").click();
        steps(&mut h);
        let s = h.state();
        assert!(s.stage.carry.is_none() && s.stage.said.starts_with("Carried over from downloaded wolf.glb: wolf_attack, played by attack"), "{}", s.stage.said);
        assert_eq!((s.ws.made_clips("cow"), s.ws.project.db.models.len()), (vec!["wolf_attack".to_string()], models));
        assert!(!s.ws.carry_open("file:downloaded wolf.glb:48") && !dir.join("models/downloaded wolf.glb").exists(), "nothing of it is held or copied");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_piece_and_a_props_model_have_no_list_of_what_they_lack() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let db = rustpg_engine::project::Project::load(&root.join("example_project")).unwrap().db;
        let piece = db.models.iter().find(|m| m.part.is_some()).unwrap().id.clone();
        let prop = db.props.iter().map(|p| p.model.clone()).find(|m| db.model(m).is_some() && !db.characters.iter().any(|c| c.appearance.model == *m)).unwrap();
        for id in [piece, prop] {
            let (mut h, dir) = harness("none", &id, &[&id]);
            h.run();
            assert!(h.query_by_label_contains("What this model still lacks").is_none(), "{id}");
            let s = h.state().stage.status(&h.state().ws, &id);
            assert!(s.contains(" lacks=- "), "{s}");
            // Nor does the check ask them for a walk or a blow.
            assert!(h.query_by_label_contains("no clip for the animation").is_none() && h.state().ws.model_checked(&id).missing.is_empty(), "{id}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
