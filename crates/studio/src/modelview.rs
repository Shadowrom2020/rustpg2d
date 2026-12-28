//! The model workshop's 3D view: the model drawn by the game's own pass from any side (a drag turns
//! it, the wheel zooms), its skeleton over it in the pose shown, a bone picked by a click, and any clip
//! its files hold played, paused and looked at in a moment. Nothing here changes the project.
//!
//! The pose, its joints' places and the camera are the engine's (`Models::clip_pose`, `Orbit`): the
//! picture and what is drawn over it go through the same matrix.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use eframe::egui_wgpu::RenderState;
use editor_core::Workspace;
use rustpg_engine::defs::Appearance;
use rustpg_engine::render::model::{ClipOf, ClipPose, Orbit};

/// The picture's size.
const SIZE: egui::Vec2 = vec2(440.0, 380.0);
/// Degrees a point of a drag turns.
const TURN: f32 = 0.5;
/// The least and the most zoom.
const ZOOM: (f32, f32) = (0.5, 10.0);
/// A click further than this from every bone picks none (window points).
const NEAR: f32 = 30.0;
/// The script's words that are this view's (`ModelStage::word` hands them on).
pub const WORDS: [&str; 10] = ["turn", "zoom", "bone", "boneat", "bones", "clip", "time", "play", "pause", "loop"];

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
    /// The window's clock at the last frame (the time runs on by what passed since).
    last: Option<f64>,
    /// Where the joints are in the window, for clicks and the script.
    places: Vec<(String, egui::Pos2)>,
    screen: Option<gfx::Screen>,
    input: gfx::input::Input,
    texture: Option<(crate::thumbs::Registered, (u32, u32))>,
}

impl Default for ModelView {
    fn default() -> ModelView {
        ModelView { orbit: Orbit::default(), clip: None, time: 0.0, playing: false, looping: true, bone: None, bones: true, last: None, places: Vec::new(), screen: None, input: Default::default(), texture: None }
    }
}

/// `yaw` degrees as -180 to 180.
fn wrapped(yaw: f32) -> f32 {
    (yaw + 180.0).rem_euclid(360.0) - 180.0
}

/// The clips the shown model's files hold, mapped to an animation or not: name and seconds.
fn clips(ws: &Workspace, look: &Appearance) -> Vec<(String, f32)> {
    ws.assets.models.info(&look.model).map(|i| i.clips).unwrap_or_default()
}

impl ModelView {
    /// How long the clip shown lasts (0 at rest).
    fn seconds(&self, clips: &[(String, f32)]) -> f32 {
        self.clip.as_ref().and_then(|n| clips.iter().find(|c| c.0 == *n)).map_or(0.0, |c| c.1)
    }

    /// `seen=YAW,ELEVATIONxZOOM bone=NAME|- clip=NAME|- at=S/S playing|paused [loop] [bones=off]` for scripts.
    pub fn status(&self, ws: &Workspace, look: &Appearance) -> String {
        let o = &self.orbit;
        let zoom = (o.zoom * 100.0).round() / 100.0;
        let name = |n: &Option<String>| n.clone().unwrap_or("-".into());
        format!(
            "seen={:.0},{:.0}x{zoom} bone={} clip={} at={:.2}/{:.2} {}{}{}",
            o.yaw,
            o.elevation,
            name(&self.bone),
            name(&self.clip),
            self.time,
            self.seconds(&clips(ws, look)),
            if self.playing { "playing" } else { "paused" },
            if self.looping { " loop" } else { "" },
            if self.bones { "" } else { " bones=off" }
        )
    }

    /// The script's words ([`WORDS`]): `turn YAW ELEVATION` (degrees) or `turn game`, `zoom N`, `bone NAME|-`,
    /// `boneat NAME` (where it is in the window), `bones on|off`, `clip NAME|-`, `time SECONDS`, `play`, `pause`,
    /// `loop on|off`.
    pub fn word(&mut self, ws: &Workspace, look: &Appearance, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let number = |i: usize, help: &str| arg(i).parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(help.to_string());
        let rest = args.get(1..).unwrap_or_default().join(" ");
        match arg(0) {
            "turn" if arg(1) == "game" => self.orbit = Orbit::default(),
            "turn" => {
                let help = "turn YAW ELEVATION|game";
                (self.orbit.yaw, self.orbit.elevation) = (wrapped(number(1, help)?), number(2, help)?.clamp(-90.0, 90.0));
            }
            "zoom" => self.orbit.zoom = number(1, "zoom NUMBER")?.clamp(ZOOM.0, ZOOM.1),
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
            "clip" if rest == "-" => self.show_clip(None),
            "clip" => {
                let clips = clips(ws, look);
                let found = clips.iter().find(|c| c.0 == rest).ok_or_else(|| format!("no clip {rest} (it has {})", clips.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")))?;
                self.show_clip(Some(found.0.clone()));
            }
            "time" => {
                self.time = number(1, "time SECONDS")?.clamp(0.0, self.seconds(&clips(ws, look)));
                self.playing = false;
            }
            "play" => {
                let seconds = self.seconds(&clips(ws, look));
                if seconds <= 0.0 {
                    return Err("nothing to play: choose a clip first (clip NAME)".into());
                }
                self.play(seconds);
            }
            "pause" => self.playing = false,
            "loop" => self.looping = arg(1) != "off",
            other => return Err(format!("{other}: {}", WORDS.join(", "))),
        }
        Ok(())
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

    pub fn show(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, look: &Appearance) {
        let clips = clips(ws, look);
        // (A clip its files don't hold any more: at rest.)
        if self.clip.as_ref().is_some_and(|n| !clips.iter().any(|c| c.0 == *n)) {
            self.show_clip(None);
        }
        let seconds = self.seconds(&clips);
        self.run(ui, seconds);
        ui.horizontal_top(|ui| {
            self.canvas(ui, ws, rs, look);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("From every side").strong());
                ui.weak("Drag to turn it, the wheel zooms, a click picks the nearest bone.");
                ui.horizontal(|ui| {
                    if ui.button("As the game sees it").on_hover_text("From 30 degrees above, turned as a figure looking south is on a map").clicked() {
                        self.orbit = Orbit::default();
                    }
                    ui.checkbox(&mut self.bones, "Bones").on_hover_text("Its skeleton drawn over it");
                });
                ui.label(match &self.bone {
                    Some(b) => format!("Bone: {b}"),
                    None => "No bone is picked".to_string(),
                });
                ui.add_space(6.0);
                self.clip_row(ui, &clips, seconds);
                if seconds > 0.0 {
                    self.strip(ui, seconds);
                }
            });
        });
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
    fn clip_row(&mut self, ui: &mut egui::Ui, clips: &[(String, f32)], seconds: f32) {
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
                    self.playing = false;
                } else {
                    self.play(seconds);
                }
            }
            ui.checkbox(&mut self.looping, "Loop");
            ui.label(format!("{:.2} / {seconds:.2} s", self.time));
        });
    }

    /// The clip's time: a ruler and the playhead, dragged to look at a moment.
    fn strip(&mut self, ui: &mut egui::Ui, seconds: f32) {
        let width = ui.available_width().clamp(200.0, 640.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "The clip's time"));
        let p = ui.painter_at(rect);
        let v = ui.visuals();
        p.rect_filled(rect, 3.0, v.extreme_bg_color);
        p.rect_stroke(rect, 3.0, v.widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
        let (left, wide) = (rect.left() + 6.0, rect.width() - 12.0);
        let x_of = |t: f32| left + t / seconds * wide;
        // A tick every tenth of a second (every second in a long clip), a number every fifth.
        let step = if seconds > 6.0 { 1.0 } else { 0.1 };
        for k in 0..=(seconds / step + 1e-3) as u32 {
            let (x, big) = (x_of(k as f32 * step), k % 5 == 0);
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.top() + if big { 9.0 } else { 5.0 })], Stroke::new(1.0_f32, v.weak_text_color()));
            if big {
                p.text(pos2(x + 2.0, rect.top() + 3.0), egui::Align2::LEFT_TOP, format!("{:.1}", k as f32 * step), egui::FontId::proportional(9.0), v.weak_text_color());
            }
        }
        let x = x_of(self.time);
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0_f32, if v.dark_mode { Color32::from_rgb(255, 90, 90) } else { Color32::from_rgb(210, 30, 30) }));
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
            self.time = ((at.x - left) / wide * seconds).clamp(0.0, seconds);
            self.playing = false;
        }
    }

    /// The model seen as `orbit` says, its skeleton over it; turned, zoomed and picked on.
    fn canvas(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, look: &Appearance) {
        let (rect, resp) = ui.allocate_exact_size(SIZE, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The model in 3D"));
        self.places.clear();
        if resp.dragged() {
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
        let clip = self.clip.as_deref().map_or(ClipOf::Rest, ClipOf::Named);
        let Some(pose) = ws.assets.models.clip_pose(&ws.project.db, look, clip, self.time) else { return };
        self.draw(ui, ws, rs, &pose, rect);
        if let Some((texture, _)) = &self.texture {
            painter.image(texture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        // The joints through the matrix the picture was drawn with.
        let to = pose.to_picture(&self.orbit, gfx::prelude::vec2(rect.width(), rect.height()));
        let at: Vec<egui::Pos2> = pose.joints.iter().map(|j| to(j.at())).map(|p| rect.min + vec2(p.x, p.y)).collect();
        self.places = pose.joints.iter().map(|j| j.name.clone()).zip(at.iter().copied()).collect();
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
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
        if let Some(k) = picked {
            let text = painter.layout_no_wrap(pose.joints[k].name.clone(), egui::FontId::proportional(13.0), Color32::WHITE);
            // (Beside the joint, inside the picture.)
            let p = (at[k] + vec2(10.0, -8.0) - vec2(0.0, text.size().y)).clamp(rect.min + vec2(4.0, 4.0), (rect.max - text.size() - vec2(4.0, 4.0)).max(rect.min));
            painter.rect_filled(Rect::from_min_size(p, text.size()).expand(3.0), 3.0, Color32::from_black_alpha(180));
            painter.galley(p, text, Color32::WHITE);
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
