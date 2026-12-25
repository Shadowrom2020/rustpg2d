//! The character workshop, at the top of a character's tab: the figure large as the game
//! draws it (with what it wears and holds), turning or seen from a side, walking, standing,
//! striking; beside it its look as things to pick: the model from cards, the pieces that
//! model can wear, the colour of each of its features from swatches.
//!
//! What a look can be is worked out in `editor_core::looks`.

use eframe::egui::{self, Color32, Sense, Stroke};
use eframe::egui_wgpu::RenderState;
use editor_core::looks;
use editor_core::Workspace;
use rustpg_engine::defs::{Appearance, ColorFeature, EquipSlot, NO_PART};
use rustpg_engine::refactor::RefKind;
use rustpg_engine::state::Equipment;
use rustpg_engine::entity::Facing;
use rustpg_engine::render::character::{Anim, LAYOUT_FRAMES};
use rustpg_engine::render::model::{anim_req, Gear, PoseReq};

/// The preview's height.
pub const PREVIEW: egui::Vec2 = egui::vec2(220.0, 250.0);
const ANIMS: [(&str, &str); 5] = [("Walk", "The walk cycle"), ("Idle", "Standing still"), ("Attack", "Wind-up, swing, follow-through, recover"), ("Hurt", "Just hit"), ("Die", "Defeated: falls, then lies (its model's die clip; without one it stands)")];
pub const SIDES: [(Facing, &str); 4] = [(Facing::Down, "Front"), (Facing::Left, "Left"), (Facing::Up, "Back"), (Facing::Right, "Right")];

/// The slots whose items show on the figure, and the others (worn magic items, a tool, ammunition).
const SHOWN: [EquipSlot; 6] = [EquipSlot::Weapon, EquipSlot::Offhand, EquipSlot::Head, EquipSlot::Body, EquipSlot::Clothing, EquipSlot::Back];
const MORE: [EquipSlot; 9] = [EquipSlot::Tool, EquipSlot::Ammo, EquipSlot::Neck, EquipSlot::Cloak, EquipSlot::Belt, EquipSlot::Feet, EquipSlot::Hands, EquipSlot::Ring, EquipSlot::Ring2];

pub struct CharStage {
    pub facing: Facing,
    /// Turning around, a side every second and a half.
    pub turning: bool,
    /// 0 walk, 1 idle, 2 attack, 3 hurt.
    pub anim: u8,
    /// The model cards are shown (else the current model's name with *Change…*).
    pub choosing: bool,
    search: String,
    /// The slot whose items are offered under the slots.
    pub slot: Option<EquipSlot>,
    item_search: String,
    /// The slots of worn magic items, tool and ammunition are shown too.
    pub more: bool,
    /// *Start from…*: the project's other characters are shown, to take the look of one.
    pub starting: bool,
    from_search: String,
    /// The character as one document (its rules, day, talk, shop, loot, where it stands), read
    /// again when the history moves or every few seconds (the maps' files are read for it).
    doc: Option<(usize, f64, editor_core::chardoc::CharacterDoc)>,
    /// A placed one clicked: the map tab goes to it (the shell takes it).
    pub go_to: Option<(String, u32)>,
    /// A character of the asset library picked under *Start from…*: its look is taken.
    from_library: Option<String>,
    /// The library's characters' pictures.
    lib_pictures: LibPictures,
    /// The build the figures under *Change…* are offered in (`looks::in_build`): `None` = as
    /// each was made, `""` = its race's first (slim or sturdy), else a build's name (`strong`).
    pub build: Option<String>,
}

/// Pictures of a list of the asset library's assets: each one looked at as a small project of
/// its own (`Workspace::library_look_of`: it and what it needs), a few kept, one more looked at
/// a frame, so a long list fills in as it is scrolled.
#[derive(Default)]
pub struct LibPictures {
    looks: Vec<(String, Box<Workspace>, crate::thumbs::Thumbs, u64)>,
    frame: u64,
    looked: bool,
}

/// How many library assets are kept looked at.
const LIB_LOOKS: usize = 32;

impl LibPictures {
    pub fn begin_frame(&mut self, rs: Option<&RenderState>) {
        self.frame += 1;
        self.looked = false;
        if let Some(rs) = rs {
            for (_, ws, t, _) in &mut self.looks {
                t.begin_frame(ws, rs);
            }
        }
    }

    /// The picture of library asset `id` (None while it isn't looked at yet).
    pub fn of(&mut self, ws: &Workspace, rs: &RenderState, kind: RefKind, id: &str) -> Option<crate::thumbs::Thumb> {
        if let Some(k) = self.looks.iter().position(|l| l.0 == id) {
            let l = &mut self.looks[k];
            l.3 = self.frame;
            return l.2.of(&l.1, rs, kind, id);
        }
        if self.looked {
            return None;
        }
        if self.looks.len() >= LIB_LOOKS {
            // (Only one that wasn't shown in the last frames goes: with as many on screen as
            // are kept, the others wait for a scroll, instead of taking turns every frame.)
            let k = self.looks.iter().enumerate().filter(|(_, l)| l.3 + 2 < self.frame).min_by_key(|(_, l)| l.3).map(|(k, _)| k)?;
            let mut gone = self.looks.remove(k);
            gone.2.free(rs);
        }
        self.looked = true;
        let look = ws.library_look_of(kind, id)?;
        let mut thumbs = crate::thumbs::Thumbs::default();
        thumbs.begin_frame(&look, rs);
        self.looks.push((id.to_string(), Box::new(look), thumbs, self.frame));
        let l = self.looks.last_mut().expect("pushed");
        l.2.of(&l.1, rs, kind, id)
    }

    /// How many are looked at (the script's status).
    pub fn len(&self) -> usize {
        self.looks.len()
    }
}

impl Default for CharStage {
    fn default() -> CharStage {
        CharStage { facing: Facing::Down, turning: true, anim: 1, choosing: false, search: String::new(), slot: None, item_search: String::new(), more: false, starting: false, from_search: String::new(), doc: None, go_to: None, from_library: None, lib_pictures: LibPictures::default(), build: None }
    }
}

/// The animation frame of preview mode `anim` at time `t` (an attack plays its four frames, then rests).
fn preview_anim(anim: u8, t: f64) -> Anim {
    match anim {
        1 => Anim::Idle(0),
        2 => {
            let k = (t * 6.0) as u32 % 7;
            if k < 4 {
                Anim::Attack(k)
            } else {
                Anim::Idle(0)
            }
        }
        3 => Anim::Hurt,
        // Falls in 2.5 s, lies a moment, gets up for the next fall.
        4 => Anim::Die(((t % 3.5 / 2.5).min(1.0) * 1000.0) as u16),
        _ => Anim::Walk((t * 7.0) as u32 % LAYOUT_FRAMES),
    }
}

fn swatch(ui: &mut egui::Ui, c: [u8; 3], on: bool, name: String) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
    if on {
        ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
    }
    resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
}

/// The colour of one feature: as drawn, one of the feature's offered colours, any other.
fn feature_colors(ui: &mut egui::Ui, f: &ColorFeature, a: &mut Appearance) -> bool {
    let mut changed = false;
    let current = a.colors.get(&f.name).copied();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        ui.label(f.label());
        let drawn = ui.selectable_label(current.is_none(), "As drawn").on_hover_text(if f.default.is_some() { "The model's own colour" } else { "The colours it was painted in" });
        drawn.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current.is_none(), format!("{}: as drawn", f.label())));
        if drawn.clicked() && current.is_some() {
            a.colors.remove(&f.name);
            changed = true;
        }
        for (k, c) in f.colors.iter().enumerate() {
            if swatch(ui, *c, current == Some(*c), format!("{}: colour {}", f.label(), k + 1)).clicked() {
                a.colors.insert(f.name.clone(), *c);
                changed = true;
            }
        }
        let mut any = current.unwrap_or_else(|| f.shades.get(f.shades.len() / 2).copied().unwrap_or([128, 128, 128]));
        let r = ui.color_edit_button_srgb(&mut any).on_hover_text("Any other colour (for this character only: the character creator offers the feature's colours)");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, format!("{}: any colour", f.label())));
        if r.changed() {
            a.colors.insert(f.name.clone(), any);
            changed = true;
        }
    });
    changed
}

/// A figure drawn into `rect` as the game draws it, playing `anim` (animation, time, once: see
/// `PoseReq`), seen from `facing`: as large as it stands tall, on its feet.
#[allow(clippy::too_many_arguments)]
pub fn draw_figure(ui: &mut egui::Ui, rect: egui::Rect, ws: &Workspace, rs: &RenderState, thumbs: &mut crate::thumbs::Thumbs, look: &Appearance, gear: &Gear, anim: (&str, f32, bool), facing: Facing) {
    let (anim, time, once) = anim;
    let req = PoseReq { look, gear, anim, time, once, facing, turn: 0, bust: false };
    // As large as the figure standing still is tall (so the size holds from pose to
    // pose), on its feet; what reaches further (a spear, a swung arm) as far as the box does.
    // (A wolf or an owlbear is longer than tall: its side has to fit too.)
    let bare = Gear::default();
    let still = |facing| PoseReq { look, gear: &bare, anim: "idle", time: 0.0, once: true, facing, turn: 0, bust: false };
    let (front, side) = (thumbs.pose(ws, rs, &still(Facing::Down)), thumbs.pose(ws, rs, &still(Facing::Left)));
    // (It stands on its feet in the middle: a head or a tail reaching far to one
    // side needs that much room on both.)
    let size = front.zip(side).map(|(f, s)| (f.height.max(s.height), f.reach.max(s.reach)));
    match (thumbs.pose(ws, rs, &req), size) {
        (Some(pose), Some((tall, reach))) => {
            let k = ((rect.height() - 36.0) / tall).min((rect.width() / 2.0 - 12.0) / reach).min(6.0);
            let stands = egui::pos2(rect.center().x, rect.max.y - 16.0);
            let whole = egui::Rect::from_min_size(stands - pose.feet.to_vec2() * k, pose.thumb.size * k);
            ui.painter_at(rect).image(pose.thumb.texture, whole, pose.thumb.uv, Color32::WHITE);
        }
        _ => {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "drawing…", egui::FontId::default(), Color32::GRAY);
        }
    }
    // (It moves: the next frame is wanted while it is in view.)
    if ui.is_rect_visible(rect) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

impl CharStage {
    /// What the figures under *Change…* are offered in: "As made", "Slim or sturdy" (`""`), "Strong"…
    fn build_label(build: Option<&str>) -> String {
        match build {
            None => "As made".to_string(),
            Some("") => "Slim or sturdy".to_string(),
            Some(b) => {
                let mut c = b.replace('_', " ");
                if let Some(f) = c.get_mut(0..1) {
                    f.make_ascii_uppercase();
                }
                c
            }
        }
    }

    /// The figures offered under *Change…* (searched by `filter`), each as the look it gives in the
    /// chosen build: (figure id, its name, the look). In a build: only the figures made on a body
    /// of a race that has it, a look once (a race's three bodies give the same one).
    fn offered(&self, db: &rustpg_engine::defs::Database, filter: &str) -> Vec<(String, String, Appearance)> {
        let mut out: Vec<(String, String, Appearance)> = Vec::new();
        for (id, name) in looks::figures(db).into_iter().filter(|(id, name)| filter.is_empty() || id.to_lowercase().contains(filter) || name.to_lowercase().contains(filter)) {
            let (mut id, mut name) = (id, name);
            let look = match &self.build {
                None => Appearance { model: id.clone(), ..Default::default() },
                Some(b) => match looks::in_build(db, &id, b) {
                    Some(a) => a,
                    None => continue,
                },
            };
            // (A race's body is offered as the body of that build, by its name.)
            if look.parts.is_empty() && look.model != id {
                name = db.model(&look.model).map_or_else(|| look.model.clone(), |m| m.label().to_string());
                id = look.model.clone();
            }
            if !out.iter().any(|o| o.2 == look) {
                out.push((id, name, look));
            }
        }
        out
    }

    /// The script's line: `ID model= facing=|turning anim= parts=slot:piece… colors=feature:rrggbb…`.
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        let Some(c) = ws.project.db.character(id) else { return "-".into() };
        let a = &c.appearance;
        let parts: Vec<String> = a.parts.iter().map(|(s, p)| format!("{s}:{p}")).collect();
        let colors: Vec<String> = a.colors.iter().map(|(f, c)| format!("{f}:{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect();
        let side = if self.turning { "turning".to_string() } else { format!("{:?}", self.facing) };
        let wears: Vec<String> = EquipSlot::ALL.iter().filter_map(|slot| c.equipment.item(*slot).map(|i| format!("{}:{i}", slot.label().to_lowercase().replace(' ', "_")))).collect();
        let build = match self.build.as_deref() {
            None => "as-made",
            Some("") => "first",
            Some(b) => b,
        };
        format!("{id} model={} facing={side} anim={} parts=[{}] colors=[{}] wears=[{}] slots={} features={} libpictures={} build={build}", if a.model.is_empty() { "-" } else { &a.model }, ANIMS[(self.anim as usize).min(ANIMS.len() - 1)].0.to_lowercase(), parts.join(" "), colors.join(" "), wears.join(" "), looks::piece_slots(&ws.project.db, &a.model).len(), looks::look_features(&ws.project.db, a).len(), self.lib_pictures.len())
    }

    /// The script's words: `model ID`, `part SLOT ID|-|own`, `color FEATURE RRGGBB|-`, `random`,
    /// `from CHARACTER` (its look: model, pieces, colours), `wear SLOT ITEM|-`,
    /// `face front|left|back|right|turn`, `anim walk|idle|attack|hurt|die`.
    /// Returns why not, if not.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) -> Result<(), String> {
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        let Some(pos) = ws.project.db.characters.iter().position(|c| c.id == id) else { return Err(format!("there is no character {id}")) };
        let mut a = ws.project.db.characters[pos].appearance.clone();
        let mut eq = ws.project.db.characters[pos].equipment.clone();
        match arg(0) {
            "" => return Ok(()),
            "wear" => {
                let slot = EquipSlot::parse(arg(1)).ok_or_else(|| format!("{} is no slot (weapon, offhand, head, body, clothing, back…)", arg(1)))?;
                match arg(2) {
                    "-" => looks::wear(&mut eq, slot, None),
                    item if looks::items_for(&ws.project.db, slot).iter().any(|(i, _)| i == item) => looks::wear(&mut eq, slot, Some(item)),
                    item => return Err(format!("{item} doesn't go there (these do: {})", looks::items_for(&ws.project.db, slot).iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
            "face" => {
                match SIDES.iter().find(|(_, l)| l.eq_ignore_ascii_case(arg(1))) {
                    Some((f, _)) => (self.facing, self.turning) = (*f, false),
                    None => self.turning = true,
                }
                return Ok(());
            }
            "anim" => {
                self.anim = ANIMS.iter().position(|(l, _)| l.eq_ignore_ascii_case(arg(1))).ok_or("anim walk|idle|attack|hurt|die")? as u8;
                return Ok(());
            }
            "model" => {
                if !ws.project.db.has(rustpg_engine::refactor::RefKind::Model, arg(1)) {
                    return Err(format!("there is no model {}", arg(1)));
                }
                looks::set_model(&mut a, arg(1));
            }
            "part" => {
                let slots = looks::piece_slots(&ws.project.db, &a.model);
                let slot = slots.iter().find(|s| s.slot == arg(1)).ok_or_else(|| format!("this model has no slot {} (it has: {})", arg(1), slots.iter().map(|s| s.slot.as_str()).collect::<Vec<_>>().join(", ")))?;
                match arg(2) {
                    "own" => looks::set_piece(&mut a, &slot.slot, None),
                    "-" => looks::set_piece(&mut a, &slot.slot, Some(NO_PART)),
                    p if slot.pieces.iter().any(|x| x.0 == p) => looks::set_piece(&mut a, &slot.slot, Some(p)),
                    p => return Err(format!("no piece {p} fits (these do: {})", slot.pieces.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
            "color" => {
                if arg(2) == "-" {
                    a.colors.remove(arg(1));
                } else {
                    let v = u32::from_str_radix(arg(2), 16).map_err(|_| "color FEATURE RRGGBB|-")?;
                    a.colors.insert(arg(1).to_string(), [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
                }
            }
            "random" => looks::random_colors(&mut a, &ws.project.db, (editor_core::now() * 1000.0) as u64),
            "build" => {
                self.build = match arg(1) {
                    "-" | "" => None,
                    "first" => Some(String::new()),
                    b if looks::builds(&ws.project.db).iter().any(|x| x == b) => Some(b.to_string()),
                    b => return Err(format!("no race has the build {b} (these: first, {})", looks::builds(&ws.project.db).join(", "))),
                };
                return Ok(());
            }
            "preset" => match self.offered(&ws.project.db, "").into_iter().find(|o| o.0 == arg(1)) {
                Some((_, _, look)) => a = Appearance { size: a.size, ..look },
                None => return Err(format!("{} is no figure offered in the build {}", arg(1), Self::build_label(self.build.as_deref()).to_lowercase())),
            },
            "library" => {
                println!("[char] {}", ws.look_from_library(id, arg(1))?);
                return Ok(());
            }
            "from" => match ws.project.db.character(arg(1)).filter(|_| arg(1) != id) {
                Some(c) => a = c.appearance.clone(),
                None => return Err(format!("there is no other character {}", arg(1))),
            },
            "doc" => {
                if let Some(d) = ws.character_doc(id) {
                    println!("[char] {}", d.line());
                    for (title, lines) in [("rules", &d.rules), ("talk", &d.talk), ("shop", &d.shop), ("loot", &d.loot)] {
                        for l in lines {
                            println!("[char]   {title}: {l}");
                        }
                    }
                }
                return Ok(());
            }
            "goto" => {
                let d = ws.character_doc(id).unwrap_or_default();
                let p = d.placed.get(arg(1).parse::<usize>().unwrap_or(0)).ok_or("goto K: the K-th placed one (0 first)")?;
                self.go_to = Some((p.map.clone(), p.uid));
                return Ok(());
            }
            other => return Err(format!("char {other}: model, part, color, random, build, preset, from, library, wear, face, anim, doc, goto")),
        }
        CharStage::put(ws, pos, a, eq);
        Ok(())
    }

    fn put(ws: &mut Workspace, pos: usize, a: Appearance, eq: Equipment) -> bool {
        let c = &ws.project.db.characters[pos];
        let (look, gear) = (c.appearance != a, c.equipment != eq);
        if !look && !gear {
            return false;
        }
        let name = if c.name.is_empty() { c.id.clone() } else { c.name.clone() };
        ws.begin(&if look { format!("Change the look of {name}") } else { format!("Change what {name} wears") });
        let c = &mut ws.project.db.characters[pos];
        (c.appearance, c.equipment) = (a, eq);
        ws.stale = true;
        true
    }

    /// The workshop. True when it changed the character.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, id: &str) -> bool {
        let Some(pos) = ws.project.db.characters.iter().position(|c| c.id == id) else { return false };
        if self.starting {
            ws.lib.ensure_loaded();
        }
        self.lib_pictures.begin_frame(rs);
        let mut a = ws.project.db.characters[pos].appearance.clone();
        let mut eq = ws.project.db.characters[pos].equipment.clone();
        ui.horizontal_top(|ui| {
            self.preview(ui, ws, rs, thumbs, pos);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                self.look(ui, ws, rs, thumbs, &mut a, id);
                self.gear(ui, ws, rs, thumbs, &mut eq);
            });
        });
        let mut changed = CharStage::put(ws, pos, a, eq);
        if let Some(lib_id) = self.from_library.take() {
            let said = ws.look_from_library(id, &lib_id).unwrap_or_else(|e| e);
            ws.set_status(said);
            changed = true;
        }
        ui.add_space(6.0);
        self.whole(ui, ws, id);
        changed
    }

    /// The character as one document, from what it is (`Workspace::character_doc`).
    pub fn doc_of(&mut self, ws: &Workspace, id: &str, now: f64) -> Option<&editor_core::chardoc::CharacterDoc> {
        let steps = ws.timeline.done.len() + ws.timeline.undone.len() * 1000;
        if !self.doc.as_ref().is_some_and(|(s, t, _)| *s == steps && now - *t < 3.0) {
            self.doc = ws.character_doc(id).map(|d| (steps, now, d));
        }
        self.doc.as_ref().map(|d| &d.2)
    }

    /// Its rules, day, talk, shop and loot, and where it stands, as sections: each says what is
    /// set and where it is changed (the form's sections below, or the map a placed one is on).
    fn whole(&mut self, ui: &mut egui::Ui, ws: &Workspace, id: &str) {
        let now = ui.input(|i| i.time);
        let Some(d) = self.doc_of(ws, id, now).cloned() else { return };
        let mut go = None;
        egui::CollapsingHeader::new("The whole character").id_salt(("character doc", id)).default_open(true).show(ui, |ui| {
            ui.weak("What it is besides its look. Its own settings are in the form's sections below (Rules, Talk, Shop, Loot); what a placed one has of its own (its events, its day) is changed on its map.");
            {
                let mut cards: Vec<(&str, Vec<String>, &str)> = vec![("Rules", d.rules.clone(), "")];
                let day: Vec<String> = d
                    .placed
                    .iter()
                    .filter(|p| p.schedule > 0 || p.patrol > 0 || !p.activity.is_empty())
                    .map(|p| {
                        let mut what = Vec::new();
                        if p.schedule > 0 {
                            what.push(editor_core::words::count_of(p.schedule, "stop") + " in its day");
                        }
                        if p.patrol > 0 {
                            what.push(format!("a route of {}", editor_core::words::count_of(p.patrol, "point")));
                        }
                        if !p.activity.is_empty() {
                            what.push(format!("seen at work ({})", p.activity));
                        }
                        format!("{} on {}: {}", if p.name.is_empty() { "The one" } else { p.name.as_str() }, p.map, what.join(", "))
                    })
                    .collect();
                cards.push(("Day", day, "Stands where it is placed: a placed one's schedule or route is given on its map (Outliner, Inspector, Add stops on the map)."));
                cards.push(("Talk", d.talk.clone(), "No events of its own: a placed one's are on its map."));
                cards.push(("Shop", d.shop.clone(), "Sells nothing (Shop, in the form below)."));
                cards.push(("Loot", d.loot.clone(), "Drops nothing of its own (Loot, in the form below)."));
                cards_in_rows(ui, &cards);
            }
            ui.label(egui::RichText::new(format!("Where it stands ({})", d.placed.len())).strong());
            if d.placed.is_empty() {
                ui.weak("Not placed on any map yet: the Place tool puts it on one.");
            }
            egui::Grid::new(("placed", id)).num_columns(3).striped(true).show(ui, |ui| {
                for p in &d.placed {
                    let who = if p.name.is_empty() { format!("{} #{}", p.map, p.uid) } else { format!("{} on {}", p.name, p.map) };
                    if ui.link(&who).on_hover_text("Opens the map there, with it selected").clicked() {
                        go = Some((p.map.clone(), p.uid));
                    }
                    ui.weak(format!("tile {}, {}", p.tile.0, p.tile.1));
                    let mut own = Vec::new();
                    if !p.events.is_empty() {
                        own.push(p.events.join("; "));
                    }
                    for (has, what) in [(p.own_shop, "its own shop"), (p.own_loot, "its own loot"), (p.own_stats, "its own stat block")] {
                        if has {
                            own.push(what.to_string());
                        }
                    }
                    ui.label(if own.is_empty() { "as defined".to_string() } else { own.join(", ") });
                    ui.end_row();
                }
            });
        });
        if go.is_some() {
            self.go_to = go;
        }
    }

    /// The figure, and how it is looked at.
    fn preview(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, pos: usize) {
        let t = ui.input(|i| i.time);
        let facing = if self.turning { SIDES[(t / 1.5) as usize % 4].0 } else { self.facing };
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(PREVIEW, Sense::hover());
            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
            if let Some(rs) = rs {
                let c = &ws.project.db.characters[pos];
                let look = ws.assets.models.look_of(&c.appearance);
                let gear = Gear::of(&c.equipment, "", None);
                draw_figure(ui, rect, ws, rs, thumbs, &look, &gear, anim_req(preview_anim(self.anim, t), t as f32), facing);
            }
            ui.horizontal(|ui| {
                for (f, label) in SIDES {
                    if ui.selectable_label(!self.turning && self.facing == f, label).on_hover_text("Seen from this side").clicked() {
                        (self.facing, self.turning) = (f, false);
                    }
                }
                ui.toggle_value(&mut self.turning, "Turning").on_hover_text("Turns around, a side at a time");
            });
            ui.horizontal(|ui| {
                for (k, (label, tip)) in ANIMS.iter().enumerate() {
                    if ui.selectable_label(self.anim == k as u8, *label).on_hover_text(*tip).clicked() {
                        self.anim = k as u8;
                    }
                }
            });
        });
    }

    /// What it wears and holds: a box per slot with the item's picture; the one clicked offers
    /// the items that go there.
    fn gear(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, eq: &mut Equipment) {
        let db = &ws.project.db;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Wears and holds");
            ui.weak("Counts in play (damage, armor, what it drops). A weapon and what is in the left hand show in the hands, a backpack on the back; armor, headgear and clothing show when the item names a style this model has a piece of.");
        });
        ui.horizontal_wrapped(|ui| {
            let slots: Vec<EquipSlot> = SHOWN.iter().copied().chain(MORE.iter().copied().filter(|s| self.more || eq.item(*s).is_some())).collect();
            for slot in slots {
                let item = eq.item(slot).map(str::to_string);
                let name = item.as_deref().map(|i| db.item(i).map_or(i.to_string(), |d| if d.name.is_empty() { i.to_string() } else { d.name.clone() }));
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(72.0, 70.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {}", slot.label(), name.as_deref().unwrap_or("nothing"))));
                let open = self.slot == Some(slot);
                let fill = if open { ui.visuals().selection.bg_fill.gamma_multiply(0.45) } else if resp.hovered() { ui.visuals().widgets.hovered.bg_fill } else { ui.visuals().faint_bg_color };
                ui.painter().rect_filled(rect, 4.0, fill);
                let picture = egui::Rect::from_min_size(egui::pos2(rect.center().x - 20.0, rect.min.y + 4.0), egui::vec2(40.0, 40.0));
                match (&item, rs) {
                    (Some(i), Some(rs)) => {
                        if let Some(t) = thumbs.of(ws, rs, RefKind::Item, i) {
                            t.paint(ui, picture);
                        }
                    }
                    (None, _) => {
                        ui.painter().rect_stroke(picture.shrink(6.0), 3.0, Stroke::new(1.0_f32, Color32::from_gray(80)), egui::StrokeKind::Inside);
                    }
                    _ => {}
                }
                ui.painter().text(egui::pos2(rect.center().x, rect.max.y - 4.0), egui::Align2::CENTER_BOTTOM, slot.label(), egui::FontId::proportional(11.0), Color32::from_gray(if item.is_some() { 220 } else { 140 }));
                if resp.on_hover_text(match &name {
                    Some(n) => format!("{}: {n}. Click to change it.", slot.label()),
                    None => format!("{}: nothing. Click to choose.", slot.label()),
                })
                .clicked()
                {
                    self.slot = if open { None } else { Some(slot) };
                    self.item_search.clear();
                }
            }
            if ui.selectable_label(self.more, "More slots").on_hover_text("A tool, ammunition and what is worn besides: neck, cloak, belt, feet, hands, rings. They count in play and aren't drawn on the figure.").clicked() {
                self.more = !self.more;
            }
        });
        // The items that go into the slot picked.
        let Some(slot) = self.slot else { return };
        let items = looks::items_for(db, slot);
        let current = eq.item(slot).map(str::to_string);
        ui.horizontal(|ui| {
            ui.label(format!("{}:", slot.label()));
            ui.add(egui::TextEdit::singleline(&mut self.item_search).hint_text("Search the items").desired_width(200.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the items"));
            if ui.add_enabled(current.is_some(), egui::Button::new("Nothing")).on_hover_text("Takes it off").clicked() {
                looks::wear(eq, slot, None);
                self.slot = None;
            }
        });
        if items.is_empty() {
            ui.weak("This project has no item that goes there: the asset library has weapons, armor and clothing to add (New… › Item › as one of the asset library).");
        }
        let f = self.item_search.trim().to_lowercase();
        egui::ScrollArea::vertical().id_salt("items for the slot").max_height(240.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (id, name) in items.iter().filter(|(id, name)| f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f)) {
                    let r = crate::thumbs::card(ui, name, id, current.as_deref() == Some(id.as_str()), None, || rs.and_then(|rs| thumbs.of(ws, rs, RefKind::Item, id)));
                    if r.clicked() {
                        looks::wear(eq, slot, Some(id));
                        self.slot = None;
                    }
                }
            });
        });
    }

    /// The look: model, pieces, colours (`id`: the character's).
    fn look(&mut self, ui: &mut egui::Ui, ws: &Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, a: &mut Appearance, id: &str) {
        let db = &ws.project.db;
        let figures = looks::figures(db);
        // The model: its name, and cards to choose another from.
        ui.horizontal_wrapped(|ui| {
            ui.strong("Model");
            let name = figures.iter().find(|(id, _)| *id == a.model).map_or_else(|| if a.model.is_empty() { "none (the mannequin)".to_string() } else { format!("{} (missing)", a.model) }, |(_, n)| n.clone());
            ui.label(name);
            if ui.selectable_label(self.choosing, "Change…").on_hover_text("Shows the project's figures to choose from. Another model has other colours and wears other pieces: those chosen for this one go.").clicked() {
                self.choosing = !self.choosing;
            }
            let features = looks::look_features(db, a);
            if ui.add_enabled(features.iter().any(|f| !f.colors.is_empty()), egui::Button::new("Random colours")).on_hover_text("One of the offered colours for every feature that offers some").clicked() {
                looks::random_colors(a, db, (ui.input(|i| i.time) * 1000.0) as u64);
            }
            if ui.selectable_label(self.starting, "Start from…").on_hover_text("The look of another character of the project: its model, pieces and colours (what it wears and everything else stay this one's)").clicked() {
                self.starting = !self.starting;
                self.choosing = false;
            }
        });
        // Another character's look, from its picture.
        if self.starting {
            ui.add(egui::TextEdit::singleline(&mut self.from_search).hint_text("Search the characters").desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the characters"));
            let f = self.from_search.trim().to_lowercase();
            egui::ScrollArea::vertical().id_salt("start from").max_height(250.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for c in db.characters.iter().filter(|c| c.id != id && (f.is_empty() || c.id.to_lowercase().contains(&f) || c.name.to_lowercase().contains(&f))) {
                        let name = if c.name.is_empty() { c.id.as_str() } else { c.name.as_str() };
                        let r = crate::thumbs::card_with_id(ui, name, &c.id, name != c.id, false, None, || rs.and_then(|rs| thumbs.figure(ws, rs, &c.appearance)));
                        if r.on_hover_text(format!("Looks like {name}: its model, pieces and colours")).clicked() {
                            *a = c.appearance.clone();
                            self.starting = false;
                        }
                    }
                });
            });
            // The asset library's characters: their look comes with the models, pieces and
            // items it needs.
            match ws.lib.lib.as_ref() {
                Some(lib) => {
                    let list: Vec<(String, String)> = editor_core::defs::list(&lib.db, RefKind::Character).into_iter().filter(|(cid, name)| f.is_empty() || cid.to_lowercase().contains(&f) || name.to_lowercase().contains(&f)).collect();
                    ui.label(egui::RichText::new(format!("From the asset library ({})", list.len())).strong()).on_hover_text("Their look and what they wear and hold: the models, pieces and items it needs come into the project");
                    egui::ScrollArea::vertical().id_salt("start from library").max_height(250.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (lid, lname) in &list {
                                let name = if lname.is_empty() { lid.as_str() } else { lname.as_str() };
                                let pics = &mut self.lib_pictures;
                                let r = crate::thumbs::card_with_id(ui, name, lid, name != lid, false, None, || rs.and_then(|rs| pics.of(ws, rs, RefKind::Character, lid)));
                                if r.on_hover_text(format!("Looks like the library's {name}, wearing what it wears")).clicked() {
                                    self.from_library = Some(lid.clone());
                                    self.starting = false;
                                }
                            }
                        });
                    });
                }
                None => {
                    ui.weak(ws.lib.error.clone().unwrap_or_else(|| "The asset library is read...".to_string()));
                }
            }
        }
        if figures.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, "This project has no 3D models yet: add figures from the asset library. Until then characters are drawn as the mannequin.");
        }
        if self.choosing {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search the figures").desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the figures"));
                // The figures in another build of their race: its body wearing their pieces.
                let l = ui.label("Build");
                let builds = looks::builds(db);
                egui::ComboBox::from_id_salt("figures build")
                    .selected_text(Self::build_label(self.build.as_deref()))
                    .show_ui(ui, |ui| {
                        for b in [None, Some(String::new())].into_iter().chain(builds.into_iter().map(Some)) {
                            let label = Self::build_label(b.as_deref());
                            ui.selectable_value(&mut self.build, b, label);
                        }
                    })
                    .response
                    .on_hover_text("The figures in a build of their race: its body of that build wearing their pieces (a figure whose race has no such build is left out). As made: each as its model is.")
                    .labelled_by(l.id);
            });
            let f = self.search.trim().to_lowercase();
            let offered = self.offered(db, &f);
            if offered.is_empty() && self.build.is_some() {
                ui.weak("No figure comes in this build: their races' bodies don't.");
            }
            egui::ScrollArea::vertical().id_salt("figures").max_height(250.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (id, name, look) in &offered {
                        let on = if self.build.is_some() { look.model == a.model && look.parts == a.parts } else { *id == a.model };
                        let r = crate::thumbs::card_with_id(ui, name, id, name != id, on, None, || rs.and_then(|rs| thumbs.figure(ws, rs, look)));
                        if r.clicked() {
                            if self.build.is_some() {
                                *a = Appearance { size: a.size, ..look.clone() };
                            } else {
                                looks::set_model(a, id);
                            }
                            self.choosing = false;
                        }
                    }
                });
            });
        }
        // The pieces this model can wear.
        let slots = looks::piece_slots(db, &a.model);
        if !slots.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong("Pieces");
                ui.weak("What this model can wear. Equipment that shows on the figure (an armour, a helmet, a cloak) takes its slot while it is worn.");
            });
            egui::Grid::new("pieces").num_columns(2).show(ui, |ui| {
                for s in &slots {
                    let l = ui.label(s.label());
                    let chosen = a.parts.get(&s.slot).cloned();
                    let mut pick = chosen.clone();
                    egui::ComboBox::from_id_salt(("piece", &s.slot)).selected_text(s.chosen_label(chosen.as_deref())).width(220.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, None, s.own_label());
                        ui.selectable_value(&mut pick, Some(NO_PART.to_string()), "None");
                        for (pid, label) in &s.pieces {
                            ui.selectable_value(&mut pick, Some(pid.clone()), label);
                        }
                    }).response.labelled_by(l.id);
                    if pick != chosen {
                        looks::set_piece(a, &s.slot, pick.as_deref());
                    }
                    ui.end_row();
                }
            });
        }
        // The colour of each feature.
        let features = looks::look_features(db, a);
        ui.add_space(4.0);
        ui.strong("Colours");
        if features.is_empty() {
            ui.weak("This model has no colour features: its skin, hair, clothing… are marked on the model (its tab, Colour features) to recolour it here.");
        }
        for f in &features {
            feature_colors(ui, f, a);
        }
    }
}

/// The whole character's cards (title, lines, what an empty one says) in rows as wide as the
/// tab: as many as fit side by side, one under the other when the tab is narrow. egui's wrapping
/// layout can't wrap a frame (its size is known only after it is drawn), so the rows are counted here.
pub fn cards_in_rows(ui: &mut egui::Ui, cards: &[(&str, Vec<String>, &str)]) {
    const CARD: f32 = 250.0;
    let frame = egui::Frame::group(ui.style());
    let edge = frame.total_margin().sum().x;
    let gap = ui.spacing().item_spacing.x;
    let avail = ui.available_width().max(60.0);
    let across = (((avail + gap) / (CARD + edge + gap)).floor() as usize).max(1);
    let width = if across == 1 { (avail - edge).clamp(40.0, CARD) } else { CARD };
    for row in cards.chunks(across) {
        ui.horizontal_top(|ui| {
            for (title, lines, none) in row {
                frame.show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.label(egui::RichText::new(*title).strong());
                        if lines.is_empty() && !none.is_empty() {
                            ui.weak(*none);
                        }
                        for l in lines {
                            ui.add(egui::Label::new(l.as_str()).wrap());
                        }
                    });
                });
            }
        });
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        stage: CharStage,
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

    fn look(s: &State) -> &Appearance {
        &s.ws.project.db.character("guard").unwrap().appearance
    }

    #[test]
    fn a_character_starts_from_a_character_of_the_asset_library() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-charshop-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        // (The starter library as it is in the repository: never the machine's own.)
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        let owlbear = ws.lib.lib.as_ref().unwrap().db.character("owlbear").unwrap().appearance.model.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1400.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(ui.ctx().memory(|m| m.focused()).map(|id| id.value()));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "guard");
            },
            State { ws, stage: CharStage::default(), thumbs: Default::default(), dir },
        );
        h.run();
        h.get_by_label("Start from…").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the characters");
        search.focus();
        search.type_text("owlbear");
        h.run();
        h.get_by_label_contains("From the asset library (");
        h.get_by_label("Owlbear  (owlbear)").click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.project.db.character("guard").unwrap().appearance.model, owlbear);
        assert!(s.ws.project.db.model(&owlbear).is_some(), "its model came along");
        assert_eq!(s.ws.timeline.done.last().map(|c| c.label.as_str()), Some("Change the look of Town Guard"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_whole_characters_cards_keep_to_the_tabs_width() {
        let cards: Vec<(&str, Vec<String>, &str)> = ["Rules", "Day", "Talk", "Shop", "Loot"].iter().map(|t| (*t, vec![format!("{t}: a line long enough to need wrapping in a narrow card")], "")).collect();
        for width in [1000.0, 620.0, 300.0] {
            let cards = cards.clone();
            let mut h = Harness::builder().with_size(egui::vec2(width, 900.0)).build_ui(move |ui| cards_in_rows(ui, &cards));
            h.run();
            let mut tops = Vec::new();
            for t in ["Rules", "Day", "Talk", "Shop", "Loot"] {
                let r = h.get_by_label(t).rect();
                assert!(r.right() <= width, "{t} at {r:?} in a tab {width} wide");
                tops.push(r.top());
            }
            let rows = { let mut t = tops.clone(); t.dedup_by(|a, b| (*a - *b).abs() < 1.0); t.len() };
            assert!(rows > 1, "five cards of 250 never fit in one row of {width}");
            if width < 400.0 {
                assert_eq!(rows, 5, "one under the other when narrow");
            }
        }
    }

    #[test]
    fn the_whole_character_is_one_document_with_links_to_where_it_stands() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-charshop-doc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        // (Never the asset library of the machine the tests run on.)
        ws.lib.error = Some("no library in tests".into());
        let id = ws.project.db.characters.iter().find(|c| c.shop.is_some()).expect("a shopkeeper").id.clone();
        let doc = ws.character_doc(&id).unwrap();
        assert!(!doc.placed.is_empty());
        let shown = id.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1600.0)).build_ui_state(
            move |ui, s: &mut State| {
                s.ws.history_frame(ui.ctx().memory(|m| m.focused()).map(|id| id.value()));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, &shown);
            },
            State { ws, stage: CharStage::default(), thumbs: Default::default(), dir },
        );
        h.run();
        h.get_by_label("The whole character");
        h.get_by_label(format!("Where it stands ({})", doc.placed.len()).as_str());
        h.get_by_label(doc.shop[0].as_str());
        // A placed one clicked: the map is asked for, with it.
        let p = &doc.placed[0];
        let who = if p.name.is_empty() { format!("{} #{}", p.map, p.uid) } else { format!("{} on {}", p.name, p.map) };
        h.get_by_label(who.as_str()).click();
        h.run();
        assert_eq!(h.state().stage.go_to, Some((p.map.clone(), p.uid)));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The figures of the races' bodies are all called *Slim*, *Strong* or *Heavy*: the id under the name tells them apart.
    #[test]
    fn the_figures_cards_say_their_ids() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-charshop-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.lib.error = Some("no library in tests".into());
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1000.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(ui.ctx().memory(|m| m.focused()).map(|id| id.value()));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "guard");
            },
            State { ws, stage: CharStage::default(), thumbs: Default::default(), dir },
        );
        h.run();
        h.get_by_label("Change…").click();
        h.run();
        let offered = h.state().stage.offered(&h.state().ws.project.db, "");
        let strong = offered.iter().filter(|(_, name, _)| name == "Strong").count();
        assert!(strong > 1, "several figures have one name: {strong}");
        // Every figure has a card of its own, found by its name and id (a card without a name of its own says it once).
        for (id, name, _) in &offered {
            let label = if name == id { name.clone() } else { format!("{name}  ({id})") };
            assert_eq!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, &label).count(), 1, "{label}");
        }
        // The same on *Start from…*, where the cards are characters.
        h.get_by_label("Start from…").click();
        h.run();
        let elder = h.state().ws.project.db.character("elder").unwrap().name.clone();
        h.get_by_role_and_label(egui::accesskit::Role::Button, &format!("{elder}  (elder)"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_figures_come_in_each_build_of_their_race() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-charshop-builds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.lib.error = Some("no library in tests".into());
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1000.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(ui.ctx().memory(|m| m.focused()).map(|id| id.value()));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "guard");
            },
            State { ws, stage: CharStage::default(), thumbs: Default::default(), dir },
        );
        h.run();
        h.get_by_label("Change…").click();
        h.run();
        // As made: every figure, the wizard on his slim body.
        assert!(h.query_all_by_label("Wizard  (wizard)").next().is_some() && h.query_all_by_label("Troll  (troll)").next().is_some());
        // The heavy build: the wizard on the heavy body in his robe and hat; the troll (no race's
        // body) and the goliath's strong (its race has none) are left out.
        // (Searched first: the race's own bodies are cards named "Heavy" too.)
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the figures");
        search.focus();
        search.type_text("wizard");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Build").click();
        h.run();
        h.get_by_label("Heavy").click();
        h.run();
        assert_eq!(h.state().stage.build.as_deref(), Some("heavy"));
        let offered: Vec<String> = h.state().stage.offered(&h.state().ws.project.db, "").into_iter().map(|o| o.0).collect();
        assert!(!offered.iter().any(|id| id == "troll" || id == "hero" || id == "hero_strong") && offered.iter().any(|id| id == "hero_heavy" || id == "goliath_heavy"), "{offered:?}");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Wizard  (wizard)").click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(look(s).model, "hero_heavy");
        assert_eq!((look(s).parts.get("outfit").map(String::as_str), look(s).parts.get("headwear").map(String::as_str)), (Some("robe"), Some("wizard_hat")));
        assert!(!s.stage.choosing);
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Change the look of Town Guard");
        assert!(s.stage.status(&s.ws, "guard").ends_with(" build=heavy"), "{}", s.stage.status(&s.ws, "guard"));
        // The script's words: the strong build, the villager in it.
        let s = h.state_mut();
        s.stage.word(&mut s.ws, "guard", &["build".into(), "strong".into()]).unwrap();
        s.stage.word(&mut s.ws, "guard", &["preset".into(), "villager".into()]).unwrap();
        assert_eq!((look(s).model.as_str(), look(s).parts.get("outfit").map(String::as_str)), ("hero_strong", Some("clothes")));
        assert!(s.stage.word(&mut s.ws, "guard", &["preset".into(), "troll".into()]).is_err());
        assert!(s.stage.word(&mut s.ws, "guard", &["build".into(), "lanky".into()]).is_err());
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_characters_pieces_colours_and_model_are_picked() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-charshop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.lib.error = Some("no library in tests".into());
        ws.history_frame(None);
        let before = ws.project.db.character("guard").expect("the example has a guard").appearance.clone();
        let clothing = looks::look_features(&ws.project.db, &before).into_iter().find(|f| f.name == "clothing").expect("his clothing can be coloured");
        assert!(looks::piece_slots(&ws.project.db, &before.model).iter().any(|s| s.slot == "headwear"));
        let other = looks::figures(&ws.project.db).into_iter().find(|(id, _)| *id != before.model).expect("another figure");
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(ui.ctx().memory(|m| m.focused()).map(|id| id.value()));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "guard");
            },
            State { ws, stage: CharStage::default(), thumbs: Default::default(), dir },
        );
        h.run();
        // No headwear, from the slot's list.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Headwear").click();
        h.run();
        h.get_by_label("None").click();
        h.run();
        h.run();
        assert_eq!(look(h.state()).parts.get("headwear").map(String::as_str), Some(NO_PART));
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Change the look of Town Guard");
        // His clothing in the second colour it offers, then as drawn again.
        h.get_by_label("Clothing: colour 2").click();
        h.run();
        h.run();
        assert_eq!(look(h.state()).colors.get("clothing"), Some(&clothing.colors[1]));
        h.get_by_label("Clothing: as drawn").click();
        h.run();
        h.run();
        assert!(!look(h.state()).colors.contains_key("clothing"));
        // Seen from the left, striking.
        h.get_by_label("Left").click();
        h.get_by_label("Attack").click();
        h.run();
        assert!(h.state().stage.facing == Facing::Left && !h.state().stage.turning && h.state().stage.anim == 2);
        // What he holds: the slot says so; clicked, it offers the weapons, searched; one picked
        // is in his hand, as a step called what it is.
        let had = h.state().ws.project.db.character("guard").unwrap().equipment.item(EquipSlot::Weapon).map(str::to_string).expect("the guard holds a weapon");
        let other_weapon = looks::items_for(&h.state().ws.project.db, EquipSlot::Weapon).into_iter().find(|(id, _)| *id != had).expect("another weapon");
        let held = h.state().ws.project.db.item(&had).unwrap().name.clone();
        h.get_by_label(&format!("Weapon: {held}")).click();
        h.run();
        assert_eq!(h.state().stage.slot, Some(EquipSlot::Weapon));
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the items");
        search.focus();
        search.type_text(&other_weapon.0);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, other_weapon.1.as_str()).click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.project.db.character("guard").unwrap().equipment.item(EquipSlot::Weapon), Some(other_weapon.0.as_str()));
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Change what Town Guard wears");
        assert!(s.stage.slot.is_none());
        // Nothing in the hand; and undone twice he holds what he held.
        h.get_by_label(&format!("Weapon: {}", other_weapon.1)).click();
        h.run();
        h.get_by_label("Nothing").click();
        h.run();
        h.run();
        assert!(h.state().ws.project.db.character("guard").unwrap().equipment.item(EquipSlot::Weapon).is_none());
        h.get_by_label("Weapon: nothing");
        h.state_mut().ws.undo().unwrap();
        h.state_mut().ws.undo().unwrap();
        h.run();
        assert_eq!(h.state().ws.project.db.character("guard").unwrap().equipment.item(EquipSlot::Weapon), Some(had.as_str()));
        // Another model from the cards: what was chosen for the old one goes.
        let other_card = format!("{}  ({})", other.1, other.0);
        assert!(h.query_all_by_label(&other_card).next().is_none(), "the cards are shown on request");
        h.get_by_label("Change…").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the figures");
        search.focus();
        search.type_text(&other.0);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, &other_card).click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(look(s).model, other.0);
        assert!(look(s).parts.is_empty() && look(s).colors.is_empty() && !s.stage.choosing);
        // Another character's look, from its card: one step, model, pieces and colours with it.
        let elder = h.state().ws.project.db.character("elder").expect("the example has an elder").clone();
        h.get_by_label("Start from…").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the characters");
        search.focus();
        search.type_text("elder");
        h.run();
        assert!(h.query_all_by_label_contains("(guard)").next().is_none(), "not itself, and searched");
        h.get_by_role_and_label(egui::accesskit::Role::Button, &format!("{}  (elder)", elder.name)).click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(look(s), &elder.appearance);
        assert!(!s.stage.starting);
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Change the look of Town Guard");
        // (The word does the same.)
        h.state_mut().ws.undo().unwrap();
        let st = h.state_mut();
        st.stage.word(&mut st.ws, "guard", &["from".into(), "elder".into()]).unwrap();
        assert_eq!(look(h.state()), &elder.appearance);
        let st = h.state_mut();
        assert!(st.stage.word(&mut st.ws, "guard", &["from".into(), "guard".into()]).is_err(), "not from itself");
        // Every step undone, he looks as he did.
        while h.state().ws.timeline.done.last().is_some_and(|c| c.label == "Change the look of Town Guard") {
            h.state_mut().ws.undo().unwrap();
        }
        assert_eq!(look(h.state()), &before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
