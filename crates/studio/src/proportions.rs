//! The build of a body in the model workshop's 3D view: two bars across the picked bone, W for its width and D for its depth, dragged to make its flesh
//! wider or narrower; beside the picture the same by numbers, the other side of the body with it, the bones that are changed, and a build saved as a
//! model of its own. What it does is `editor_core::proportions`; the view (`modelview.rs`) shows it while no clip is edited.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use editor_core::gimbal::LETTER;
use editor_core::proportions::{Across, Bars, Stretch, RANGE};
use editor_core::Workspace;
use gfx::prelude::{Mat4, Vec2, Vec3};

/// The bars' colours, W's and D's; each has its letter too (the gimbal's axes are others).
const COLORS: [Color32; 2] = [Color32::from_rgb(255, 170, 60), Color32::from_rgb(200, 140, 255)];
/// The list of changed bones is as tall as this before it scrolls (window points).
const LIST: f32 = 96.0;
const HELP: &str = "build width|depth [BONE] NUMBER | build mirror on|off | build reset [all] | build offer on|off | build leave on|off | build save ID [NAME]";

/// *Save as a new build…* while it is open.
#[derive(Default)]
struct NewBuild {
    name: String,
    /// The id typed; empty: made from the model's and the name.
    id: String,
    /// It was brought into sight when it opened.
    shown: bool,
}

pub struct Proportions {
    /// The bone on the other side is changed too.
    pub mirror: bool,
    /// Saving a new build gives the model it is made from its proportions back.
    pub leave: bool,
    /// The character creator offers a new build where it offers the model it is made from.
    pub offer: bool,
    saving: Option<NewBuild>,
    /// The bars as last drawn, one of them being dragged, how many drags there were (each is a step of its own).
    bars: Option<Bars>,
    held: Option<Stretch>,
    drags: u32,
    /// The bar under the pointer.
    under: Option<Across>,
}

impl Default for Proportions {
    fn default() -> Proportions {
        Proportions { mirror: true, leave: true, offer: true, saving: None, bars: None, held: None, drags: 0, under: None }
    }
}

fn flat(p: egui::Pos2) -> Vec2 {
    gfx::prelude::vec2(p.x, p.y)
}

fn spot(p: Vec2) -> egui::Pos2 {
    pos2(p.x, p.y)
}

impl Proportions {
    /// A bar is being dragged: the view stays as it is.
    pub fn dragging(&self) -> bool {
        self.held.is_some()
    }

    /// Whether a bar lies under `p`: a click there picks no bone.
    pub fn over(&self, p: egui::Pos2) -> bool {
        self.bars.is_some_and(|b| b.pick(flat(p)).is_some())
    }

    /// Where the middle of the width's (0) or the depth's (1) bar is in the window.
    #[cfg(test)]
    pub fn middle_of(&self, k: usize) -> Option<egui::Pos2> {
        self.bars.map(|b| spot(b.middle(Across::ALL[k])))
    }

    /// The bars on `bone` (None: none are shown) as they were drawn last in the picture, whose response is `resp`: one taken hold of and dragged. What it did
    /// is returned, and [`Proportions::draw`] draws them anew.
    pub fn drag(&mut self, ui: &egui::Ui, ws: &mut Workspace, id: &str, bone: Option<&str>, resp: &egui::Response) -> Option<Result<String, String>> {
        let rect = resp.rect;
        let left = egui::PointerButton::Primary;
        let seen = self.bars.take().zip(bone);
        let (mut taken, mut under) = (None, None);
        for (a, at) in seen.iter().flat_map(|(b, _)| b.letters()).filter(|(_, at)| rect.contains(spot(*at))) {
            let r = ui.interact(Rect::from_center_size(spot(at), egui::Vec2::splat(LETTER * 2.0)).intersect(rect), ui.scope_id().with(("build", id, a.letter())), Sense::drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.name()));
            taken = taken.or(r.drag_started_by(left).then_some(a));
            under = under.or(r.hovered().then_some(a));
        }
        let (origin, pointer, down, keys) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos(), i.pointer.primary_down(), i.modifiers));
        if let (Some((bars, _)), Some(from)) = (seen, origin) {
            if resp.drag_started_by(left) {
                taken = bars.pick(flat(from));
            }
            if let Some(a) = taken {
                (self.held, self.drags) = (Some(Stretch::new(a, bars, flat(from))), self.drags + 1);
            }
        }
        // (As long as the button is held, wherever the letter goes meanwhile.)
        self.held = self.held.take().filter(|_| down && bone.is_some());
        self.under = under.or_else(|| resp.hover_pos().and_then(|p| seen.and_then(|(b, _)| b.pick(flat(p))))).filter(|_| !down);
        if self.held.is_some() || self.under.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let (held, p, bone) = (self.held.as_mut()?, pointer?, bone?);
        if !held.to(flat(p), keys.shift, keys.ctrl || keys.command) {
            return None;
        }
        crate::shell::hold_step(ui.ctx(), ("build dragged", id, self.drags));
        Some(ws.build_set(id, bone, held.across, held.value, self.mirror))
    }

    /// The bars on `bone`, whose joint is at `joint` in the pose shown, drawn over the picture; with the value beside the one that is dragged.
    pub fn draw(&mut self, painter: &egui::Painter, ws: &Workspace, id: &str, (bone, joint): (&str, Mat4), to: impl Fn(Vec3) -> Vec2, viewer: Vec3) {
        let (Ok(grip), Ok(now)) = (ws.build_grip(id, bone, joint), ws.build_now(id, bone)) else { return };
        let bars = Bars::seen(to, viewer, &grip, &now);
        self.bars = Some(bars);
        let edge = Color32::from_black_alpha(180);
        for a in Across::ALL {
            let ends = bars.ends(a).map(spot);
            let own = COLORS[a as usize];
            if !bars.usable(a) {
                painter.line_segment(ends, Stroke::new(1.5_f32, own.gamma_multiply(0.3)));
                continue;
            }
            let held = self.held.map(|h| h.across);
            let (color, wide) = match held {
                Some(h) if h != a => (own.gamma_multiply(0.4), 2.0_f32),
                Some(_) => (Color32::WHITE, 4.0),
                None if self.under == Some(a) => (Color32::WHITE, 4.0),
                None => (own, 3.0),
            };
            painter.line_segment(ends, Stroke::new(wide + 2.5, edge));
            painter.line_segment(ends, Stroke::new(wide, color));
            // (A short cross stroke at each end: not the gimbal's arrows.)
            let way = (ends[0] - ends[1]).normalized();
            let across = vec2(-way.y, way.x) * 6.0;
            for e in ends {
                painter.line_segment([e - across * 1.15, e + across * 1.15], Stroke::new(wide + 2.5, edge));
                painter.line_segment([e - across, e + across], Stroke::new(wide, color));
            }
        }
        for (a, at) in bars.letters() {
            let lit = self.held.map(|h| h.across).or(self.under) == Some(a);
            let color = if lit { Color32::WHITE } else { COLORS[a as usize] };
            painter.rect(Rect::from_center_size(spot(at), vec2(17.0, 17.0)), 3.0, Color32::from_rgb(24, 26, 32), Stroke::new(1.5_f32, color), egui::StrokeKind::Inside);
            painter.text(spot(at), egui::Align2::CENTER_CENTER, a.letter(), egui::FontId::proportional(12.0), color);
        }
        if let Some(h) = self.held {
            let rect = painter.clip_rect();
            let text = painter.layout_no_wrap(h.across.said(h.value), egui::FontId::proportional(14.0), Color32::WHITE);
            let p = (spot(bars.ends(h.across)[0]) + vec2(-text.size().x / 2.0, 20.0)).clamp(rect.min + vec2(6.0, 6.0), (rect.max - text.size() - vec2(6.0, 6.0)).max(rect.min));
            painter.rect_filled(Rect::from_min_size(p, text.size()).expand(4.0), 3.0, Color32::from_black_alpha(215));
            painter.galley(p, text, Color32::WHITE);
        }
    }

    /// The rows beside the picture; a bone clicked in the list becomes the picked one. What was done said.
    pub fn rows(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, bone: &mut Option<String>) -> Option<Result<String, String>> {
        let mut done = None;
        ui.add_space(4.0);
        ui.separator();
        ui.label(egui::RichText::new("Proportions").strong()).on_hover_text(
            "How wide and how deep the flesh of the picked bone is: dragged by the bars W and D on it in the picture, or typed here. The joints stay where they are, so every clip fits and what is worn follows. \
             How long a bone is can't be changed: its joints would move, and every clip with them",
        );
        match bone.as_ref().map(|b| ws.build_now(id, b)) {
            None => drop(ui.weak("Pick a bone: it is made wider or narrower.")),
            Some(Err(e)) => drop(ui.weak(e)),
            Some(Ok(now)) => {
                let twin = ws.build_twin(id, &now.bone);
                ui.horizontal(|ui| {
                    for (a, v, help) in [
                        (Across::Width, now.width, "Times as wide as it was built: sideways as the body stands at rest; of a bone that runs sideways, an arm, up and down. The bar W"),
                        (Across::Depth, now.depth, "Times as deep as it was built: front to back. The bar D"),
                    ] {
                        ui.label(a.label()).on_hover_text(help);
                        let mut v = v;
                        let r = ui.add(egui::DragValue::new(&mut v).range(RANGE.0..=RANGE.1).clamp_existing_to_range(false).speed(0.005).max_decimals(2).prefix("x "));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("Times the {}", a.label().to_lowercase())));
                        if r.changed() {
                            crate::shell::hold_step(ui.ctx(), ("build", id, &now.bone, a.letter()));
                            done = Some(ws.build_set(id, &now.bone, a, v, self.mirror));
                        }
                    }
                    let any = (now.width, now.depth) != (1.0, 1.0);
                    let r = ui.add_enabled(any, egui::Button::new("Reset")).on_hover_text("This bone as it was built; with Mirror to the other side the other one too");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, any, "Reset the bone's proportions"));
                    if r.clicked() {
                        done = Some(ws.build_reset(id, Some(&now.bone), self.mirror));
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.mirror, "Mirror to the other side").on_hover_text("The bone of the same name on the other side gets the same numbers: LeftArm and RightArm together");
                    ui.weak(match &twin {
                        Some(t) if self.mirror => format!("{t} too"),
                        Some(t) => format!("{t} stays"),
                        None => "It has no other side".to_string(),
                    });
                });
            }
        }
        let changed = ws.build_changed(id);
        if !changed.is_empty() {
            ui.weak(format!("{} changed:", editor_core::words::count_of(changed.len(), "bone")));
            egui::ScrollArea::vertical().id_salt(("bones changed", id)).max_height(LIST).auto_shrink([false, true]).show(ui, |ui| {
                for b in &changed {
                    let picked = bone.as_ref().is_some_and(|p| p.eq_ignore_ascii_case(&b.bone));
                    let r = ui.selectable_label(picked, editor_core::proportions::said(b)).on_hover_text("Picks this bone");
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("Changed bone {}", b.bone)));
                    if r.clicked() {
                        // (By its name in the skeleton, whatever the definition writes.)
                        *bone = ws.build_now(id, &b.bone).ok().map(|n| n.bone).or(bone.take());
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!changed.is_empty(), egui::Button::new("Reset all")).on_hover_text("Every bone as it was built").clicked() {
                done = Some(ws.build_reset(id, None, self.mirror));
            }
            let r = ui.add_enabled(!changed.is_empty(), egui::Button::new("Save as a new build…").selected(self.saving.is_some()));
            if r.on_hover_text("A model of its own with these proportions, on the same file: clips, colours and what it wears go along").on_disabled_hover_text("Make a bone wider or narrower first").clicked() {
                self.saving = if self.saving.is_some() { None } else { Some(NewBuild::default()) };
            }
        });
        if !changed.is_empty() {
            done = self.new_build(ui, ws, id).or(done);
        }
        done
    }

    /// *Save as a new build…*: its name and id, whether the character creator offers it, whether the model it is made from is left as it was.
    fn new_build(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Option<Result<String, String>> {
        let new = self.saving.as_mut()?;
        let label = ws.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        let mut done = None;
        let group = ui.group(|ui| {
            ui.horizontal(|ui| {
                let l = ui.label("Name of the build").on_hover_text("As the character creator lists it, when it offers this figure");
                ui.add(egui::TextEdit::singleline(&mut new.name).desired_width(150.0).hint_text("Stout")).labelled_by(l.id);
            });
            let made = format!("{id}_{}", if new.name.trim().is_empty() { "build".to_string() } else { editor_core::defs::id_from_name(&new.name) });
            ui.horizontal(|ui| {
                let l = ui.label("Its id").on_hover_text("What characters and scripts name it by: letters, digits, _ and -. Left empty it is made from the name");
                ui.add(egui::TextEdit::singleline(&mut new.id).desired_width(150.0).hint_text(&made)).labelled_by(l.id);
            });
            let back = match ws.build_was(id).filter(|w| Some(*w) != ws.project.db.model(id).map(|m| &m.bone_scales[..])) {
                Some([]) => "every bone as built".to_string(),
                Some(w) => format!("{} changed", editor_core::words::count_of(w.len(), "bone")),
                None => "it wasn't changed".to_string(),
            };
            let offered = ws.build_offered(id);
            let help = "On: the races that have this figure among their bodies get the new one too, so a player can choose it. Off: only the characters you give it to have it. What this figure can wear fits it either way";
            let mut never = false;
            ui.add_enabled(offered, egui::Checkbox::new(if offered { &mut self.offer } else { &mut never }, "Offer it in the character creator")).on_hover_text(help).on_disabled_hover_text(format!("The character creator doesn't offer {label} either"));
            ui.checkbox(&mut self.leave, format!("and leave {label} as it was ({back})")).on_hover_text("The model it is made from gets back the proportions it had before they were changed here");
            ui.horizontal(|ui| {
                let named = !new.name.trim().is_empty() || !new.id.trim().is_empty();
                if ui.add_enabled(named, egui::Button::new("Save the build")).on_disabled_hover_text("Name it first").clicked() {
                    let own = if new.id.trim().is_empty() { made } else { new.id.trim().to_string() };
                    done = Some(ws.build_save(id, &own, &new.name, self.offer, self.leave));
                }
                if ui.button("Cancel").clicked() {
                    done = Some(Ok(String::new()));
                }
            });
        });
        if !std::mem::replace(&mut new.shown, true) {
            group.response.scroll_to_me(None);
        }
        // (Said at the window's foot too: beside the picture it is further down.)
        if let Some(Ok(said) | Err(said)) = done.as_ref().filter(|d| d.as_ref().map_or(true, |s| !s.is_empty())) {
            ws.set_status(said.clone());
        }
        if done.as_ref().is_some_and(|d| d.is_ok()) {
            self.saving = None;
        }
        done
    }

    /// `build …` of the script ([`HELP`]): the picked bone's, or that of the bone named, which is picked then.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, bone: &mut Option<String>, args: &[String]) -> Result<String, String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let on = |v: &str| match v {
            "on" => Ok(true),
            "off" => Ok(false),
            _ => Err(HELP.to_string()),
        };
        match arg(1) {
            w @ ("width" | "depth") => {
                let v = args.get(2..).and_then(|r| r.last()).and_then(|v| v.parse::<f32>().ok()).ok_or(HELP)?;
                if args.len() > 3 {
                    *bone = Some(ws.build_now(id, &args[2..args.len() - 1].join(" "))?.bone);
                }
                let own = bone.clone().ok_or("pick a bone first (bone NAME)")?;
                ws.build_set(id, &own, if w == "width" { Across::Width } else { Across::Depth }, v, self.mirror)
            }
            "mirror" => {
                self.mirror = on(arg(2))?;
                Ok(format!("The other side {}", if self.mirror { "goes with it" } else { "stays" }))
            }
            "leave" => {
                self.leave = on(arg(2))?;
                Ok(format!("Saving a new build {}", if self.leave { "leaves this one as it was" } else { "keeps these proportions here too" }))
            }
            "offer" => {
                self.offer = on(arg(2))?;
                Ok(format!("A new build {}", if self.offer { "is offered in the character creator" } else { "isn't offered in the character creator" }))
            }
            "reset" if arg(2) == "all" => ws.build_reset(id, None, self.mirror),
            "reset" if arg(2).is_empty() => ws.build_reset(id, Some(&bone.clone().ok_or("pick a bone first (bone NAME), or reset all")?), self.mirror),
            "save" if !arg(2).is_empty() => ws.build_save(id, arg(2), &args[3..].join(" "), self.offer, self.leave),
            _ => Err(HELP.into()),
        }
    }

    /// `build=N [width=N depth=N] [mirror=off] [offer=off] [leave=off] [stretched=width|depth:N] ` (nothing for what has no build): `Workspace::build_status`, the switches when they are off, the bar being dragged.
    pub fn status(&self, ws: &Workspace, id: &str, bone: Option<&str>) -> String {
        let own = ws.build_status(id, bone);
        if own.is_empty() {
            return own;
        }
        let held = self.held.map_or(String::new(), |h| format!(" stretched={}:{:.2}", h.across.label().to_lowercase(), h.value));
        format!("{own}{}{}{}{held} ", if self.mirror { "" } else { " mirror=off" }, if self.offer { "" } else { " offer=off" }, if self.leave { "" } else { " leave=off" })
    }
}
