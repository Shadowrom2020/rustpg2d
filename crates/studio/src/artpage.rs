//! The Generate art page: what Meshy (meshy.ai, the creator's own account) is asked to draw or
//! model, what that costs, the jobs with their progress and results, and *Add to project*.
//! The workshops open it with their thing filled in (*Generate art…* in a prop's, item's,
//! character's or 3D model's tab).
//!
//! The jobs themselves are `editor_core::art`; nothing is spent without a click here, and
//! never more than the session's budget.

use std::collections::HashMap;

use eframe::egui::{self, Color32, Sense};
use editor_core::art::{api_key, meshy, save_key, ArtKind, ArtRequest, ArtState, Job, Stage, ATTACKS, CLIP_CHOICES, EXTRAS};
use editor_core::Workspace;
use rustpg_engine::refactor::RefKind;

/// A model's points with their colours (a 3D result's turntable).
type Points = Vec<(gfx::prelude::glam::Vec3, Color32)>;

pub struct ArtPage {
    pub kind: ArtKind,
    /// What it becomes: a new id, or the item, prop or model it is made for.
    pub id: String,
    pub description: String,
    pub attack: String,
    /// Portraits: the character it is for ("" = none).
    pub portrait_for: String,
    pub female: bool,
    /// 3D characters and creatures: the figure sheet to model from ("" = a picture is drawn).
    pub from: String,
    pub extras: Vec<String>,
    /// *Draw* was clicked and waits for the second click (*Ask before spending*).
    confirm: bool,
    pub message: Option<String>,
    /// The results as egui shows them, by job: for which version.
    previews: HashMap<u32, (u32, egui::TextureHandle)>,
    /// The figure sheets offered to model from (read when the list is first opened), and the
    /// views of the one picked.
    figures: Option<Vec<(String, String)>>,
    from_views: Option<(String, Option<egui::TextureHandle>)>,
    /// A 3D result turned before it is added: by job, its points (with their colours) for which
    /// version, and how far it is turned (degrees).
    turned: HashMap<u32, (u32, Points, f32)>,
}

impl Default for ArtPage {
    fn default() -> ArtPage {
        ArtPage { kind: ArtKind::Icon, id: String::new(), description: String::new(), attack: "none".into(), portrait_for: String::new(), female: false, from: String::new(), extras: Vec::new(), confirm: false, message: None, previews: HashMap::new(), figures: None, from_views: None, turned: HashMap::new() }
    }
}

/// What a kind is made for: the definitions its id is picked from (`None`: a new id is typed).
fn made_for(kind: ArtKind) -> Option<RefKind> {
    match kind {
        ArtKind::Gear3d => Some(RefKind::Item),
        ArtKind::Prop3d => Some(RefKind::Prop),
        ArtKind::Clips3d => Some(RefKind::Model),
        _ => None,
    }
}

fn about(kind: ArtKind) -> &'static str {
    match kind {
        ArtKind::Icon => "An item's icon, 32 x 32, in the style of the project's own icons. Added as a texture and an item.",
        ArtKind::Portrait => "A portrait for dialogs. Added as a texture, and as the portrait of the character named.",
        ArtKind::Image => "A painted picture for the Show picture action.",
        ArtKind::Model3d => "A person: a turnaround picture, a 3D model of it, a skeleton and animations (walk, idle, the attack, hit, sit). Takes a few minutes.",
        ArtKind::Creature3d => "An animal or a monster: a picture and a 3D model of it, without a skeleton. Its tab offers the rig templates that make it move.",
        ArtKind::Gear3d => "The 3D model of an item, from its icon (a description guides the colours): what characters hold in their hands.",
        ArtKind::Prop3d => "The 3D model of a prop there is: a concept picture from its picture and the description, then a model stood on the ground, as wide as the prop's hitbox.",
        ArtKind::Clips3d => "More animations for a 3D model with its own skeleton: its file is rigged again and the clips fitted to its bones. No description needed.",
    }
}

/// The examples a kind's fields show while they are empty (egui's placeholders: nothing is stored,
/// so they follow the kind and never cover what was typed): (the id's, the description's). ""
/// where the field isn't shown: the kinds made for something there is pick their id from a list,
/// clips have no description.
fn hint_of(kind: ArtKind) -> (&'static str, &'static str) {
    match kind {
        ArtKind::Icon => ("moon_charm", "a silver moon charm: a thin crescent on a short chain, one small blue stone"),
        ArtKind::Portrait => ("elder_portrait", "an old village elder, white beard, a green wool hood, calm tired eyes"),
        ArtKind::Image => ("harbour_at_dusk", "a small stone harbour at dusk, two fishing boats at the quay, lanterns lit along the wall"),
        // (Nothing held: the request asks for empty hands; what a figure holds is an item's model.)
        ArtKind::Model3d => ("orc_shaman", "an orc shaman, grey-green skin, a bone necklace, a ragged red cloak, bare feet"),
        ArtKind::Creature3d => ("grey_wolf", "a grey wolf, thick grey fur with a pale belly, amber eyes, a bushy tail"),
        ArtKind::Gear3d => ("", "a slender iron spear, a leaf-shaped blade, a plain ash shaft, a leather-wrapped grip"),
        ArtKind::Prop3d => ("", "a stone well with a small wooden roof, a rope and a wooden bucket"),
        ArtKind::Clips3d => ("", ""),
    }
}

fn has_key() -> bool {
    !api_key().is_empty() || std::env::var_os("RUSTPG_MESHY_FAKE").is_some()
}

impl ArtPage {
    /// The page set up for a thing of the project (a workshop's *Generate art…*).
    pub fn set_for(&mut self, kind: RefKind, id: &str, ws: &Workspace) {
        (self.confirm, self.message) = (false, None);
        match kind {
            RefKind::Prop => (self.kind, self.id) = (ArtKind::Prop3d, id.to_string()),
            RefKind::Item => (self.kind, self.id) = (ArtKind::Gear3d, id.to_string()),
            RefKind::Model => (self.kind, self.id) = (ArtKind::Clips3d, id.to_string()),
            RefKind::Character => {
                (self.kind, self.portrait_for) = (ArtKind::Portrait, id.to_string());
                self.id = format!("{id}_portrait");
                if self.description.trim().is_empty() {
                    self.description = ws.project.db.character(id).map(|c| c.name.clone()).unwrap_or_default();
                }
            }
            _ => {}
        }
    }

    pub fn request(&self) -> ArtRequest {
        ArtRequest { kind: self.kind, id: self.id.trim().to_string(), description: self.description.clone(), attack: self.attack.clone(), portrait_for: self.portrait_for.trim().to_string(), by_agent: false, female: self.female, from: self.from.trim().to_string(), extras: self.extras.clone() }
    }

    /// Starts the job the form describes. Returns its number.
    pub fn draw(&mut self, ws: &mut Workspace) -> Result<u32, String> {
        self.confirm = false;
        match ws.start_art(self.request()) {
            Ok(id) => {
                self.message = None;
                Ok(id)
            }
            Err(e) => {
                self.message = Some(format!("{e:#}"));
                Err(format!("{e:#}"))
            }
        }
    }

    /// Adds a finished job's art to the project (as `id`, else as the id it was asked for).
    pub fn apply(&mut self, ws: &mut Workspace, job: u32, id: Option<&str>) -> Result<String, String> {
        let asked = ws.art.job(job).map(|j| j.lock().unwrap_or_else(|e| e.into_inner()).req.clone()).ok_or_else(|| format!("there is no job {job}"))?;
        let id = id.filter(|i| !i.is_empty()).unwrap_or(&asked.id).to_string();
        match ws.apply_art(job, &id) {
            Ok(said) => {
                ws.begin(&format!("Add generated art: {id}"));
                ws.refresh_refs();
                ws.stale = true;
                self.message = None;
                Ok(said)
            }
            Err(e) => {
                self.message = Some(format!("{e:#}"));
                Err(format!("{e:#}"))
            }
        }
    }

    /// The script's line: `kind=… id=… cost=N left=N key=yes|no jobs=N [said=…]`, then a line a job.
    pub fn status(&self, ws: &Workspace) -> String {
        let cost = ArtState::cost(&self.request(), &ws.art_settings.model);
        let mut out = format!("kind={} id={} cost={cost} left={} key={} jobs={}", self.kind.name(), if self.id.is_empty() { "-" } else { &self.id }, ws.art.budget_left(&ws.art_settings), if has_key() { "yes" } else { "no" }, ws.art.jobs.len());
        if !self.from.is_empty() {
            out += &format!(" from={}", self.from);
        }
        for (job, (_, points, yaw)) in &self.turned {
            out += &format!(" turned={job}@{yaw:.0}:{}", points.len());
        }
        if let Some(m) = &self.message {
            out += &format!(" said={m}");
        }
        for j in &ws.art.jobs {
            out += &format!("\n[art] {}", j.lock().unwrap_or_else(|e| e.into_inner()).line());
        }
        out
    }

    /// The script's words: `kind KIND`, `id ID`, `describe TEXT…`, `for CHARACTER`, `attack NAME`,
    /// `extras A,B`, `draw` (the cost confirmed), `redo JOB PICTURE`, `add JOB [ID]`.
    pub fn word(&mut self, ws: &mut Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        match arg(0) {
            "" => {}
            "kind" => self.kind = ArtKind::parse(arg(1)).ok_or("kind icon|portrait|image|model|creature|gear|prop|clips")?,
            "id" => self.id = arg(1).to_string(),
            "describe" => self.description = args[1..].join(" "),
            "for" => self.portrait_for = arg(1).to_string(),
            "attack" => self.attack = arg(1).to_string(),
            "extras" => self.extras = arg(1).split(',').filter(|e| !e.is_empty()).map(str::to_string).collect(),
            "from" => {
                let sheet = if arg(1) == "-" { "" } else { arg(1) };
                if !sheet.is_empty() {
                    ws.art_figure_views(sheet).map_err(|e| format!("{e:#}"))?;
                }
                self.from = sheet.to_string();
            }
            "turn" => {
                let (job, deg) = (arg(1).parse::<u32>().map_err(|_| "turn JOB DEGREES")?, arg(2).parse::<f32>().map_err(|_| "turn JOB DEGREES")?);
                match self.turned.get_mut(&job) {
                    Some(t) => t.2 = (t.2 + deg).rem_euclid(360.0),
                    None => return Err(format!("job {job} has no 3D result shown")),
                }
            }
            "draw" => {
                self.draw(ws)?;
            }
            "redo" => ws.redo_art(arg(1).parse().map_err(|_| "redo JOB PICTURE")?, arg(2)).map_err(|e| format!("{e:#}"))?,
            "add" => {
                self.apply(ws, arg(1).parse().map_err(|_| "add JOB [ID]")?, Some(arg(2)))?;
            }
            other => return Err(format!("art {other}: kind, id, describe, for, attack, extras, from, turn, draw, redo, add")),
        }
        Ok(())
    }

    /// The page. Returns a definition to open (what a job was added as).
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) -> Option<(RefKind, String)> {
        let mut open = None;
        ui.label(egui::RichText::new("Generate art").heading());
        ui.label("Meshy (meshy.ai) draws icons, portraits and pictures and models characters, creatures, items and props, with your own account. A job costs credits of that account: what it costs is on its button, and nothing is spent without a click here.");
        ui.add_space(4.0);
        self.account(ui, ws);
        ui.separator();
        self.form(ui, ws);
        ui.separator();
        // The jobs, the newest first.
        let jobs: Vec<Job> = ws.art.jobs.iter().rev().map(|j| j.lock().unwrap_or_else(|e| e.into_inner()).clone()).collect();
        if jobs.iter().any(|j| matches!(j.stage, Stage::Drawing | Stage::Converting)) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        if jobs.is_empty() {
            ui.weak("No jobs yet. What is drawn appears here, with its result and Add to project.");
        }
        let (mut redo, mut add) = (None, None);
        for j in &jobs {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("{} · {}{}", j.req.kind.label(), j.req.id, if j.req.by_agent { "  (asked for by an agent)" } else { "" }));
                    match &j.stage {
                        Stage::Drawing => {
                            let steps: Vec<String> = j.pictures.iter().map(|p| format!("{} {}", p.name, if p.status == "IN_PROGRESS" { format!("{} %", p.progress) } else { p.status.to_lowercase() })).collect();
                            ui.spinner();
                            ui.label(steps.join(", "));
                        }
                        Stage::Converting => {
                            ui.spinner();
                            ui.label("converting");
                        }
                        Stage::Done => {
                            ui.label(format!("done · {} credits", j.credits()));
                        }
                        Stage::Failed(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                        }
                    }
                });
                if !j.req.description.is_empty() {
                    ui.weak(&j.req.description);
                }
                ui.horizontal_top(|ui| {
                    if let Some(t) = j.result.as_ref().and_then(|png| self.preview(ui.ctx(), j, png)) {
                        let size = t.resolution_vec2();
                        let k = (220.0 / size.y).min(420.0 / size.x).min(4.0);
                        ui.add(egui::Image::new((t.id(), size * k))).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("The result of job {}", j.id)));
                    }
                    self.turntable(ui, j);
                });
                ui.horizontal(|ui| {
                    if !matches!(j.stage, Stage::Drawing | Stage::Converting) {
                        for p in &j.pictures {
                            let cost = if j.req.kind.is_3d() { ArtState::redo_cost(j, p.name) } else { meshy::model_cost(&ws.art_settings.model) };
                            if ui.button(format!("Again: {} ({cost} credits)", p.name)).on_hover_text(if j.req.kind.is_3d() { "This step again, with the steps after it" } else { "This picture again" }).clicked() {
                                redo = Some((j.id, p.name));
                            }
                        }
                    }
                    if j.stage == Stage::Done {
                        match &j.applied {
                            Some(a) => {
                                ui.label(format!("added as {a}"));
                            }
                            None => {
                                if ui.button(egui::RichText::new("Add to project").strong()).on_hover_text("Its files are written into the project and the definitions that show it are made").clicked() {
                                    add = Some(j.id);
                                }
                            }
                        }
                    }
                });
            });
        }
        if let Some((job, picture)) = redo {
            if let Err(e) = ws.redo_art(job, picture) {
                self.message = Some(format!("{e:#}"));
            }
        }
        if let Some(job) = add {
            let asked = jobs.iter().find(|j| j.id == job).map(|j| j.req.clone());
            if let (Ok(_), Some(req)) = (self.apply(ws, job, None), asked) {
                // What it became is opened: the thing it was made for, else the new sheet.
                open = Some(match req.kind {
                    ArtKind::Gear3d => (RefKind::Item, req.id),
                    ArtKind::Prop3d => (RefKind::Prop, req.id),
                    ArtKind::Clips3d | ArtKind::Model3d | ArtKind::Creature3d => (RefKind::Model, req.id),
                    ArtKind::Portrait if !req.portrait_for.is_empty() => (RefKind::Character, req.portrait_for),
                    ArtKind::Icon => (RefKind::Item, req.id),
                    _ => (RefKind::Texture, req.id),
                });
            }
        }
        open.filter(|(k, id)| ws.project.db.has(*k, id))
    }

    /// A 3D result seen turned before it is added: its model as a cloud of coloured points,
    /// dragged round (or turned a quarter with the buttons).
    fn turntable(&mut self, ui: &mut egui::Ui, j: &Job) {
        let Some(glb) = ["clips.glb", "rig.glb", "model.glb"].iter().find_map(|n| j.made.files.iter().find(|f| f.0 == *n)).map(|f| &f.1) else { return };
        if self.turned.get(&j.id).is_none_or(|t| t.0 != j.version) {
            let yaw = self.turned.get(&j.id).map_or(30.0, |t| t.2);
            self.turned.insert(j.id, (j.version, model_points(glb), yaw));
        }
        let Some((_, points, yaw)) = self.turned.get_mut(&j.id) else { return };
        if points.is_empty() {
            return;
        }
        ui.vertical(|ui| {
            let (rect, r) = ui.allocate_exact_size(egui::vec2(220.0, 220.0), Sense::drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("The 3D result of job {}", j.id)));
            if r.dragged() {
                *yaw = (*yaw + r.drag_delta().x * 0.8).rem_euclid(360.0);
            }
            r.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag it round to see it from every side");
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
            let (s, c) = yaw.to_radians().sin_cos();
            let turned: Vec<(f32, f32, f32, Color32)> = points.iter().map(|(v, col)| (v.x * c - v.z * s, v.y, v.x * s + v.z * c, *col)).collect();
            let (mut lo, mut hi) = (egui::vec2(f32::MAX, f32::MAX), egui::vec2(f32::MIN, f32::MIN));
            for (x, y, _, _) in &turned {
                lo = lo.min(egui::vec2(*x, *y));
                hi = hi.max(egui::vec2(*x, *y));
            }
            let size = (hi - lo).max(egui::vec2(1e-4, 1e-4));
            let k = ((rect.width() - 20.0) / size.x).min((rect.height() - 20.0) / size.y);
            let mid = (lo + hi) / 2.0;
            let mut order: Vec<usize> = (0..turned.len()).collect();
            // (The far side first: what is nearer covers it.)
            order.sort_by(|a, b| turned[*a].2.total_cmp(&turned[*b].2));
            for i in order {
                let (x, y, _, col) = turned[i];
                p.circle_filled(rect.center() + egui::vec2((x - mid.x) * k, -(y - mid.y) * k), 1.6, col);
            }
            ui.horizontal(|ui| {
                if ui.small_button("Turn left").clicked() {
                    *yaw = (*yaw - 90.0).rem_euclid(360.0);
                }
                if ui.small_button("Turn right").clicked() {
                    *yaw = (*yaw + 90.0).rem_euclid(360.0);
                }
                ui.weak(format!("{yaw:.0} deg"));
            });
        });
    }

    /// The result of a job as a picture egui can show (made again when the job's changed).
    fn preview(&mut self, ctx: &egui::Context, j: &Job, png: &[u8]) -> Option<egui::TextureHandle> {
        if let Some((v, t)) = self.previews.get(&j.id) {
            if *v == j.version {
                return Some(t.clone());
            }
        }
        let mut im = rustpg_engine::imageio::Rgba::decode(png).ok()?;
        // (egui takes textures up to 2048 pixels a side.)
        let longest = im.w.max(im.h);
        if longest > 2048 {
            im = im.resized(im.w * 2048 / longest, im.h * 2048 / longest);
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([im.w as usize, im.h as usize], &im.px);
        let t = ctx.load_texture(format!("art job {}", j.id), image, egui::TextureOptions::NEAREST);
        self.previews.insert(j.id, (j.version, t.clone()));
        Some(t)
    }

    /// The Meshy account: the key, the model that draws, the session's budget.
    fn account(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) {
        let has = !api_key().is_empty();
        let mut changed = false;
        egui::CollapsingHeader::new(if has { "Your Meshy account" } else { "Your Meshy account: no key yet" }).id_salt("meshy account").default_open(!has_key()).show(ui, |ui| {
            ui.weak("The key is kept for your user only, apart from projects; agents never see it.");
            ui.horizontal(|ui| {
                let l = ui.label("API key");
                ui.add(egui::TextEdit::singleline(&mut ws.art.key_field).password(true).hint_text(if has { "saved (type to replace it)" } else { "msy_…" }).desired_width(240.0)).labelled_by(l.id);
                if ui.add_enabled(!ws.art.key_field.trim().is_empty(), egui::Button::new("Save key")).clicked() {
                    match save_key(&ws.art.key_field) {
                        Ok(()) => ws.set_status("The Meshy key is saved"),
                        Err(e) => ws.set_status(format!("The key could not be saved: {e:#}")),
                    }
                    ws.art.key_field.clear();
                    ws.art.balance = None;
                }
                if has && ui.button("Remove key").clicked() {
                    let _ = save_key("");
                    ws.art.balance = None;
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(has, egui::Button::new("Ask for the balance")).on_hover_text("Asks Meshy how many credits the account has (this costs none)").clicked() {
                    ws.art.balance = Some(meshy::balance(&api_key()).map_err(|e| format!("{e:#}")));
                }
                match &ws.art.balance {
                    Some(Ok(b)) => {
                        ui.label(format!("{b} credits"));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                    None => {}
                }
            });
            let s = &mut ws.art_settings;
            egui::Grid::new("meshy settings").num_columns(2).show(ui, |ui| {
                let l = ui.label("Pictures are drawn by");
                egui::ComboBox::from_id_salt("meshy model")
                    .selected_text(meshy::MODELS.iter().find(|m| m.0 == s.model).map_or(s.model.as_str(), |m| m.1))
                    .show_ui(ui, |ui| {
                        for (id, label, cost) in meshy::MODELS {
                            changed |= ui.selectable_value(&mut s.model, id.to_string(), format!("{label}: {cost} credits a picture")).changed();
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                let l = ui.label("Budget of a session");
                changed |= ui.add(egui::DragValue::new(&mut s.budget).range(0..=5000).suffix(" credits")).on_hover_text("Jobs (yours and agents') stop when this much was spent since the editor started").labelled_by(l.id).changed();
                ui.end_row();
                ui.label("");
                changed |= ui.checkbox(&mut s.ask, "Ask a second time before spending").changed();
                ui.end_row();
            });
        });
        if changed {
            ws.save_art_settings();
        }
    }

    /// What to make: its kind, what it is for, its description, the options of its kind; the button with its cost.
    fn form(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Make");
            for k in ArtKind::ALL {
                if ui.selectable_label(self.kind == k, k.label()).on_hover_text(about(k)).clicked() && self.kind != k {
                    // (An id picked for another kind of thing means nothing to this one.)
                    if made_for(self.kind) != made_for(k) {
                        self.id.clear();
                    }
                    (self.kind, self.confirm) = (k, false);
                }
            }
        });
        ui.weak(about(self.kind));
        let db = &ws.project.db;
        egui::Grid::new("art form").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            match made_for(self.kind) {
                // Made for something there is: picked, not typed.
                Some(kind) => {
                    let l = ui.label(format!("For the {}", kind.label().to_lowercase()));
                    let list: Vec<(String, String)> = editor_core::defs::list(db, kind).into_iter().filter(|(id, _)| kind != RefKind::Model || db.model(id).is_some_and(|m| m.part.is_none() && m.rig.is_none() && !id.starts_with("rig_"))).collect();
                    let shown = list.iter().find(|(id, _)| *id == self.id).map_or_else(|| if self.id.is_empty() { "pick one".to_string() } else { format!("{} (not there)", self.id) }, |(id, name)| if name == id || name.is_empty() { id.clone() } else { format!("{name}  ({id})") });
                    egui::ComboBox::from_id_salt("art for")
                        .selected_text(shown)
                        .width(280.0)
                        .show_ui(ui, |ui| {
                            for (id, name) in &list {
                                let label = if name == id || name.is_empty() { id.clone() } else { format!("{name}  ({id})") };
                                if ui.selectable_label(*id == self.id, label).clicked() {
                                    self.id = id.clone();
                                }
                            }
                        })
                        .response
                        .labelled_by(l.id);
                }
                None => {
                    let l = ui.label("Its id").on_hover_text("What the new texture or model is filed under: lower-case letters, digits and _");
                    ui.add(egui::TextEdit::singleline(&mut self.id).hint_text(hint_of(self.kind).0).desired_width(200.0)).labelled_by(l.id);
                }
            }
            ui.end_row();
            if self.kind != ArtKind::Clips3d {
                let l = ui.label("Description");
                ui.add(egui::TextEdit::multiline(&mut self.description).desired_rows(3).desired_width(420.0).hint_text(hint_of(self.kind).1)).labelled_by(l.id);
                ui.end_row();
            }
            if self.kind == ArtKind::Portrait {
                let l = ui.label("Portrait of").on_hover_text("Add to project makes the picture this character's dialog portrait");
                let name = db.character(&self.portrait_for).map_or_else(|| if self.portrait_for.is_empty() { "nobody (a picture only)".to_string() } else { self.portrait_for.clone() }, |c| c.name.clone());
                egui::ComboBox::from_id_salt("art portrait of")
                    .selected_text(name)
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.portrait_for, String::new(), "nobody (a picture only)");
                        for (id, name) in editor_core::defs::list(db, RefKind::Character) {
                            ui.selectable_value(&mut self.portrait_for, id.clone(), if name.is_empty() { id } else { name });
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
            }
            if self.kind == ArtKind::Model3d {
                let l = ui.label("Attack");
                egui::ComboBox::from_id_salt("art attack")
                    .selected_text(ATTACKS.iter().find(|a| a.0 == self.attack).map_or("?", |a| a.1))
                    .show_ui(ui, |ui| {
                        for (id, label) in ATTACKS {
                            ui.selectable_value(&mut self.attack, id.to_string(), label);
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut self.female, "A woman").on_hover_text("The women's sitting clip, and the model is offered to players who choose a woman");
                ui.end_row();
            }
            if matches!(self.kind, ArtKind::Model3d | ArtKind::Creature3d) {
                // The figure to model from: its standing frames are the views Meshy takes,
                // instead of a turnaround picture it draws first.
                let l = ui.label("Model it from").on_hover_text("A figure sheet of the project: its frames standing to the front, the left and the back are the views Meshy models from (the picture step is left out). Without one Meshy draws a turnaround picture first.");
                ui.vertical(|ui| {
                    egui::ComboBox::from_id_salt("art from")
                        .selected_text(if self.from.is_empty() { "a picture Meshy draws first".to_string() } else { self.from.clone() })
                        .width(280.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(self.from.is_empty(), "a picture Meshy draws first").clicked() {
                                self.from.clear();
                                self.confirm = false;
                            }
                            for (id, name) in self.figures.get_or_insert_with(|| ws.art_figure_sheets()).clone() {
                                if ui.selectable_label(self.from == id, name).clicked() {
                                    self.from = id;
                                    self.confirm = false;
                                }
                            }
                        })
                        .response
                        .labelled_by(l.id);
                    if !self.from.is_empty() {
                        if self.from_views.as_ref().is_none_or(|(s, _)| *s != self.from) {
                            let views = ws.art_figure_views(&self.from).ok().map(|im| {
                                let image = egui::ColorImage::from_rgba_unmultiplied([im.w as usize, im.h as usize], &im.px);
                                ui.ctx().load_texture(format!("art views {}", self.from), image, egui::TextureOptions::NEAREST)
                            });
                            self.from_views = Some((self.from.clone(), views));
                        }
                        match self.from_views.as_ref().and_then(|v| v.1.clone()) {
                            Some(t) => {
                                let size = t.resolution_vec2();
                                let k = (96.0 / size.y).min(300.0 / size.x);
                                ui.add(egui::Image::new((t.id(), size * k))).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The views it is modelled from"));
                            }
                            None => {
                                ui.colored_label(ui.visuals().warn_fg_color, "Its standing frames can't be read.");
                            }
                        }
                    }
                });
                ui.end_row();
            }
            if matches!(self.kind, ArtKind::Model3d | ArtKind::Clips3d) {
                ui.label("Animations").on_hover_text("3 credits each: a clip from Meshy's animation library under this name");
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(440.0);
                    let offered: Vec<&str> = if self.kind == ArtKind::Clips3d { CLIP_CHOICES.iter().map(|c| c.0).chain(EXTRAS).collect() } else { EXTRAS.to_vec() };
                    for e in offered {
                        let mut on = self.extras.iter().any(|x| x == e);
                        if ui.checkbox(&mut on, e.replace('_', " ")).changed() {
                            self.extras.retain(|x| x != e);
                            if on {
                                self.extras.push(e.to_string());
                            }
                            self.confirm = false;
                        }
                    }
                });
                ui.end_row();
            }
        });
        let req = self.request();
        let cost = ArtState::cost(&req, &ws.art_settings.model);
        let left = ws.art.budget_left(&ws.art_settings);
        // What stands in the way, said before the button is tried.
        let problem = if !has_key() {
            Some("Your Meshy account's key is missing: enter it above.".to_string())
        } else if cost > left {
            Some(format!("{cost} credits are more than the {left} left of this session's budget (above)."))
        } else {
            req.check().err().map(|e| format!("{e:#}"))
        };
        ui.horizontal(|ui| {
            let label = if self.confirm { format!("Yes, spend {cost} credits") } else { format!("Draw it: {cost} credits") };
            if ui.add_enabled(problem.is_none(), egui::Button::new(egui::RichText::new(label).strong())).clicked() {
                if ws.art_settings.ask && !self.confirm {
                    self.confirm = true;
                } else {
                    let _ = self.draw(ws);
                }
            }
            if self.confirm && ui.button("No").clicked() {
                self.confirm = false;
            }
            ui.weak(format!("{left} credits left of this session's budget"));
        });
        if let Some(p) = problem.as_ref().or(self.message.as_ref()) {
            ui.colored_label(ui.visuals().warn_fg_color, p);
        }
    }
}

/// A model file's points at rest, each with its texture's colour there: the corners and the
/// middles of its triangles (at most a few thousand). Empty when the file can't be read.
fn model_points(glb: &[u8]) -> Points {
    let Ok(m) = rustpg_engine::model::Model::load(glb) else { return Vec::new() };
    let mut pts = Vec::new();
    m.skin(&m.pose(None, 0.0), &mut pts);
    let colour = |uv: gfx::prelude::glam::Vec2| -> Color32 {
        let Some(t) = &m.texture else { return Color32::from_gray(200) };
        let (x, y) = ((uv.x.rem_euclid(1.0) * t.width as f32) as usize, (uv.y.rem_euclid(1.0) * t.height as f32) as usize);
        let k = (y.min(t.height as usize - 1) * t.width as usize + x.min(t.width as usize - 1)) * 4;
        t.bytes.get(k..k + 3).map_or(Color32::from_gray(200), |p| Color32::from_rgb(p[0], p[1], p[2]))
    };
    let mut out: Vec<(gfx::prelude::glam::Vec3, Color32)> = Vec::new();
    let tris = m.indices.as_chunks::<3>().0;
    let step = (tris.len() / 4000).max(1);
    for tri in tris.iter().step_by(step) {
        let (Some(a), Some(b), Some(c)) = (pts.get(tri[0] as usize), pts.get(tri[1] as usize), pts.get(tri[2] as usize)) else { continue };
        let (Some(va), Some(vb), Some(vc)) = (m.vertices.get(tri[0] as usize), m.vertices.get(tri[1] as usize), m.vertices.get(tri[2] as usize)) else { continue };
        out.push(((a.0 + b.0 + c.0) / 3.0, colour((va.uv + vb.uv + vc.uv) / 3.0)));
        out.push((a.0, colour(va.uv)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_examples_of_its_own() {
        let mut seen: Vec<&str> = Vec::new();
        for k in ArtKind::ALL {
            let (id, description) = hint_of(k);
            // A hint for each field the kind shows, none for one it doesn't.
            assert_eq!(id.is_empty(), made_for(k).is_some(), "{k:?}: the id is typed only for a new thing");
            assert_eq!(description.is_empty(), k == ArtKind::Clips3d, "{k:?}: every kind but clips is described");
            for h in [id, description].into_iter().filter(|h| !h.is_empty()) {
                assert!(!seen.contains(&h), "{k:?}: {h} is another kind's example too");
                assert!(h.chars().all(|c| c.is_ascii_graphic() || c == ' '), "{k:?}: plain letters only (no arrows, no emoji): {h}");
                seen.push(h);
            }
            // What the page itself would take: the id's letters, a description long enough.
            let req = ArtRequest { kind: k, id: if id.is_empty() { "some_thing".into() } else { id.into() }, description: description.into(), attack: "none".into(), portrait_for: String::new(), by_agent: false, female: false, from: String::new(), extras: if k == ArtKind::Clips3d { vec!["craft".into()] } else { Vec::new() } };
            assert!(req.check().is_ok(), "{k:?}: {:?}", req.check());
        }
        assert_eq!(seen.len(), 12, "five ids and seven descriptions");
        // A 3D character is drawn with empty hands: its example names nothing held.
        let person = hint_of(ArtKind::Model3d).1;
        assert!(!["staff", "sword", "spear", "bow", "axe", "weapon", "holding", "shield"].iter().any(|w| person.contains(w)), "{person}");
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use editor_core::art::{ArtSettings, Made3d, Picture};
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;
    use std::sync::{Arc, Mutex};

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
        page: ArtPage,
        opened: Vec<(RefKind, String)>,
    }

    // (Nothing here clicks *Draw it*: with a real key on this machine that would spend credits.
    // A job that is finished is put there as Meshy's answer would leave it.)
    #[test]
    fn a_figure_sheet_is_picked_to_model_from_and_a_3d_result_turned() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-artpage-figure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        // A figure sheet in the character layout: 4 x 8 frames of 16 x 24, each row its colour.
        let mut im = rustpg_engine::imageio::Rgba::new(64, 192);
        for y in 0..192 {
            for x in 0..64 {
                im.set(x, y, [(y / 24 * 30) as u8, 90, 200, 255]);
            }
        }
        std::fs::write(dir.join("textures/scout_figure.png"), im.encode().unwrap()).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.project.db.textures.push(rustpg_engine::defs::TextureDef { image: "textures/scout_figure.png".into(), frame_w: 16, frame_h: 24, ..rustpg_engine::defs::TextureDef::fresh("scout_figure") });
        ws.project.db.reindex();
        ws.history_frame(None);
        assert!(ws.art_figure_sheets().iter().any(|(id, _)| id == "scout_figure"));
        assert!(!ws.art_figure_sheets().iter().any(|(id, _)| ws.project.db.texture(id).is_some_and(|d| d.kind == rustpg_engine::defs::TextureKind::Emotions)), "emotions are no figures");
        let views = ws.art_figure_views("scout_figure").unwrap();
        assert_eq!((views.w, views.h, views.get(1, 1), views.get(17, 1), views.get(33, 1)), (48, 24, [120, 90, 200, 255], [150, 90, 200, 255], [210, 90, 200, 255]));
        // A finished prop job with its model file.
        let glb = std::fs::read(root.join("example_project/models/anvil_3d.glb")).unwrap();
        let req = ArtRequest { kind: ArtKind::Prop3d, id: "anvil".into(), description: String::new(), attack: "none".into(), portrait_for: String::new(), by_agent: false, female: false, from: String::new(), extras: Vec::new() };
        let made = Made3d { tasks: Vec::new(), files: vec![("model.glb", glb)] };
        let job = Job { id: 2, req, model: "nano-banana-2-lite".into(), cost: 33, pictures: vec![Picture { name: "model", task: None, status: "SUCCEEDED".into(), progress: 100, png: None, credits: 30 }], stage: Stage::Done, result: None, frame: (0, 0), applied: None, version: 1, told: true, made };
        ws.art.jobs.push(Arc::new(Mutex::new(job)));
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1000.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                if let Some(open) = s.page.show(ui, &mut s.ws) {
                    s.opened.push(open);
                }
            },
            State { ws, page: ArtPage::default(), opened: Vec::new() },
        );
        h.run();
        // A 3D character modelled from the figure: its three views shown, no picture step.
        h.get_by_label("3D character").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Model it from").click();
        h.run();
        h.get_by_label("scout_figure").click();
        h.run();
        h.run();
        h.get_by_label("The views it is modelled from");
        assert_eq!(h.state().page.request().pictures(), vec!["model", "rig", "clips"]);
        assert!(h.state().page.status(&h.state().ws).contains(" from=scout_figure"));
        // The finished model turned before it is added.
        h.get_by_label("The 3D result of job 2");
        h.get_by_label("Turn right").click();
        h.run();
        let st = h.state().page.status(&h.state().ws);
        assert!(st.contains(" turned=2@120:"), "{st}");
        let s = h.state_mut();
        s.page.word(&mut s.ws, &["turn".into(), "2".into(), "-30".into()]).unwrap();
        assert!(h.state().page.status(&h.state().ws).contains(" turned=2@90:"));
        // (Nothing was drawn: no Draw it clicked.)
        assert_eq!(h.state().ws.art.jobs.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_examples_follow_the_kind_and_what_was_typed_stays() {
        let dir = std::env::temp_dir().join(format!("rustpg-artpage-hints-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                s.page.show(ui, &mut s.ws);
            },
            State { ws, page: ArtPage::default(), opened: Vec::new() },
        );
        h.run();
        let shown = |h: &Harness<State>, role: egui::accesskit::Role, label: &str| h.get_by_role_and_label(role, label).accesskit_node().placeholder().unwrap_or_default().to_string();
        let (id_field, text_field) = (egui::accesskit::Role::TextInput, egui::accesskit::Role::MultilineTextInput);
        // Each kind its own examples, as soon as it is chosen.
        for (label, kind) in [("Item icon", ArtKind::Icon), ("3D creature", ArtKind::Creature3d), ("Painted image", ArtKind::Image), ("3D character", ArtKind::Model3d)] {
            h.get_by_label(label).click();
            h.run();
            assert_eq!(h.state().page.kind, kind);
            assert_eq!((shown(&h, id_field, "Its id"), shown(&h, text_field, "Description")), (hint_of(kind).0.to_string(), hint_of(kind).1.to_string()), "{label}");
        }
        // A prop's model: its id picked from the list, the description's example a prop's.
        h.get_by_label("Prop / building 3D model").click();
        h.run();
        assert_eq!(shown(&h, text_field, "Description"), hint_of(ArtKind::Prop3d).1);
        assert!(h.query_all_by_role(id_field).all(|n| n.accesskit_node().label().as_deref() != Some("Its id")));
        // Typed text stays when the kind changes; the example is only drawn while the field is empty.
        h.get_by_label("Portrait").click();
        h.run();
        h.get_by_role_and_label(text_field, "Description").click();
        h.run();
        h.get_by_role_and_label(text_field, "Description").type_text("a young fisher, red cap");
        h.run();
        h.get_by_role_and_label(id_field, "Its id").click();
        h.run();
        h.get_by_role_and_label(id_field, "Its id").type_text("fisher");
        h.run();
        for label in ["Item icon", "3D character", "Painted image"] {
            h.get_by_label(label).click();
            h.run();
            assert_eq!((h.state().page.id.as_str(), h.state().page.description.as_str()), ("fisher", "a young fisher, red cap"), "{label}");
            assert_eq!(h.get_by_role_and_label(text_field, "Description").accesskit_node().value().as_deref(), Some("a young fisher, red cap"));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_workshop_fills_the_form_and_a_finished_job_is_added_to_the_project() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-artpage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.art_settings = ArtSettings { model: "nano-banana-2-lite".into(), budget: 100, ask: true };
        // A finished icon job: its picture as the converter left it.
        let mut png = rustpg_engine::imageio::Rgba::new(32, 32);
        png.set(10, 10, [200, 200, 220, 255]);
        let req = ArtRequest { kind: ArtKind::Icon, id: "moon_charm".into(), description: "a silver moon charm".into(), attack: "none".into(), portrait_for: String::new(), by_agent: false, female: false, from: String::new(), extras: Vec::new() };
        let job = Job { id: 1, req, model: "nano-banana-2-lite".into(), cost: 3, pictures: vec![Picture { name: "picture", task: None, status: "SUCCEEDED".into(), progress: 100, png: None, credits: 3 }], stage: Stage::Done, result: Some(png.encode().unwrap()), frame: (32, 32), applied: None, version: 1, told: true, made: Made3d::default() };
        ws.art.jobs.push(Arc::new(Mutex::new(job)));
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                if let Some(open) = s.page.show(ui, &mut s.ws) {
                    s.opened.push(open);
                }
            },
            State { ws, page: ArtPage::default(), opened: Vec::new() },
        );
        h.run();
        // Opened from a prop's tab: the kind and the prop are filled in, and the button says what it costs.
        {
            let s = h.state_mut();
            s.page.set_for(RefKind::Prop, "sign_tavern", &s.ws);
        }
        h.run();
        assert_eq!((h.state().page.kind, h.state().page.id.as_str()), (ArtKind::Prop3d, "sign_tavern"));
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "For the prop");
        assert!(h.query_all_by_label("Draw it: 33 credits").next().is_some(), "a picture (3) and a model (30)");
        // From a character's: a portrait of that character.
        {
            let s = h.state_mut();
            s.page.set_for(RefKind::Character, "elder", &s.ws);
        }
        h.run();
        assert_eq!((h.state().page.kind, h.state().page.id.as_str(), h.state().page.portrait_for.as_str()), (ArtKind::Portrait, "elder_portrait", "elder"));
        // The finished job is listed with its result; added, the project has the icon's file
        // and an item with it, as one step, and that item's tab is asked for.
        assert!(h.query_all_by_label_contains("Item icon · moon_charm").next().is_some());
        h.get_by_label("The result of job 1");
        h.get_by_label("Add to project").click();
        h.run();
        h.run();
        let s = h.state();
        let item = s.ws.project.db.item("moon_charm").expect("the item is made");
        assert_eq!(item.icon, "icons/items/moon_charm.png");
        assert!(s.ws.project.path(&item.icon).is_file() && s.ws.project.db.texture("moon_charm").is_none());
        assert_eq!(s.opened, [(RefKind::Item, "moon_charm".to_string())]);
        assert!(h.query_all_by_label("added as moon_charm").next().is_some() && h.query_all_by_label("Add to project").next().is_none());
        assert!(s.ws.timeline.done.last().is_some_and(|c| c.label.contains("generated art")), "{:?}", s.ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(dir);
    }
}
