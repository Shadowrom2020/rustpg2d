//! *Carry clips over*, a window of the model workshop: clips of another model (of the project, of the asset library, or a `.glb` file's)
//! carried to this one through a map of their bones. The two
//! models beside each other in the same moment of a clip, this one as it would play it with the map as it is; the map as a table, each
//! bone with its partner to pick and how it was found; the source's clips to tick, with the animation each will play.
//!
//! The logic is `editor_core::carry`, `editor_core::carryfrom` and `editor_core::bonemap`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use editor_core::bonemap::BoneMap;
use editor_core::carry::Carried;
use editor_core::carryfrom::library_id;
use editor_core::modelcheck::{BASE, EXTRAS};
use editor_core::Workspace;
use rustpg_engine::defs::Appearance;
use rustpg_engine::refactor::RefKind;

use crate::charshop::LibPictures;
use crate::modelshop::anim_label;
use crate::modelview::ModelView;

/// The size of each of the two pictures.
const PICTURE: egui::Vec2 = egui::vec2(290.0, 270.0);

/// Where the clips come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Project,
    Library,
    File,
}

impl Place {
    const ALL: [(Place, &'static str, &'static str); 3] = [
        (Place::Project, "This project", "The clips of another model of the project"),
        (Place::Library, "The library", "The clips of a model of the asset library, read there: the model itself isn't taken into the project"),
        (Place::File, "A file…", "The clips of a .glb file: a Mixamo or Meshy animation, any model with a skeleton. Nothing of it but the clips carried over comes into the project"),
    ];
}

pub struct CarryWindow {
    /// Where the clips come from.
    pub place: Place,
    /// The model the clips come from ("" = none picked yet): its id, or the key of one opened from the library or a file.
    pub source: String,
    /// The file it was opened from.
    file: Option<PathBuf>,
    /// What the library's models are looked through for.
    search: String,
    /// The library's models with clips, as the list was made when its place was chosen.
    offered: Result<Vec<(String, String)>, String>,
    lib_pictures: LibPictures,
    /// The animation the window was opened for.
    pub wanted: Option<String>,
    /// The source's clips to carry, with the animation each will play ("" = none).
    pub ticks: BTreeMap<String, String>,
    /// Clips made here of the same name are replaced.
    pub replace: bool,
    /// The source's clip shown, and the moment.
    pub clip: Option<String>,
    time: f32,
    playing: bool,
    last: Option<f64>,
    /// This model's bone picked: its row and its partner are marked.
    bone: Option<String>,
    /// Its row is to be brought into view.
    reveal: bool,
    own: ModelView,
    theirs: ModelView,
    /// The map as shown, with the one kept in the project it was read from.
    map: Option<(Option<BoneMap>, Result<BoneMap, String>)>,
    /// The clip on this model, for the clip and the map it was made of.
    shown: Option<(String, Result<(), String>)>,
    said: String,
}

impl CarryWindow {
    pub fn new(wanted: Option<String>) -> CarryWindow {
        CarryWindow {
            place: Place::default(),
            source: String::new(),
            file: None,
            search: String::new(),
            offered: Ok(Vec::new()),
            lib_pictures: LibPictures::default(),
            wanted,
            ticks: BTreeMap::new(),
            replace: false,
            clip: None,
            time: 0.0,
            playing: false,
            last: None,
            bone: None,
            reveal: false,
            own: ModelView::beside("This model in the clip", PICTURE),
            theirs: ModelView::beside("The other model in the clip", PICTURE),
            map: None,
            shown: None,
            said: String::new(),
        }
    }

    /// Another model to take from: the clip that plays the animation asked for is ticked and shown, else its first one is shown.
    pub fn take_from(&mut self, ws: &mut Workspace, id: &str, source: &str) -> Result<(), String> {
        ws.bone_map(id, source)?;
        if self.source != source {
            ws.carry_let_go(&self.source);
        }
        let clips = ws.carry_clips_of(source);
        let wanted = self.wanted.as_ref().and_then(|a| ws.carry_def(source)?.clip_of(a)).map(|c| c.clip.clone()).filter(|c| clips.iter().any(|k| k.0 == *c));
        self.source = source.to_string();
        self.ticks = wanted.iter().map(|c| (c.clone(), self.wanted.clone().unwrap_or_default())).collect();
        (self.map, self.shown, self.bone) = (None, None, None);
        self.said.clear();
        self.show_clip(wanted.or_else(|| clips.first().map(|c| c.0.clone())));
        Ok(())
    }

    /// Clips are to come from `place`: another one than before has nothing picked yet.
    pub fn turn_to(&mut self, ws: &mut Workspace, place: Place) {
        if place != self.place {
            self.leave(ws);
            (self.place, self.file) = (place, None);
        }
        if place == Place::Library {
            self.offered = ws.carry_library(self.wanted.as_deref());
        }
    }

    /// Nothing is picked any more.
    pub fn leave(&mut self, ws: &mut Workspace) {
        ws.carry_let_go(&std::mem::take(&mut self.source));
        self.ticks.clear();
        (self.map, self.shown, self.bone, self.playing) = (None, None, None, false);
        self.own.given = None;
        self.said.clear();
        self.show_clip(None);
    }

    /// Library model `from`, read in the library.
    pub fn take_from_library(&mut self, ws: &mut Workspace, id: &str, from: &str) -> Result<(), String> {
        let key = ws.carry_from_library(from)?;
        self.turn_to(ws, Place::Library);
        self.take_from(ws, id, &key)
    }

    /// The `.glb` at `path`, read where it lies.
    pub fn take_from_file(&mut self, ws: &mut Workspace, id: &str, path: &Path) -> Result<(), String> {
        let key = ws.carry_from_file(path)?;
        self.turn_to(ws, Place::File);
        self.file = Some(path.to_path_buf());
        self.take_from(ws, id, &key)
    }

    /// The source is opened again when it was let go of meanwhile (another model's window had the same one).
    fn hold(&mut self, ws: &mut Workspace) {
        if ws.carry_open(&self.source) {
            return;
        }
        let again = match (library_id(&self.source), &self.file) {
            (Some(l), _) => ws.carry_from_library(l),
            (None, Some(f)) => ws.carry_from_file(f),
            _ => Err("pick the model again".into()),
        };
        if again.as_ref() != Ok(&self.source) {
            self.leave(ws);
            self.said = again.err().unwrap_or_else(|| "the file has changed: pick it again".into());
        }
    }

    fn show_clip(&mut self, clip: Option<String>) {
        (self.clip, self.time) = (clip, 0.0);
    }

    /// The map and the clip on this model as they are now.
    fn look_again(&mut self, ws: &Workspace, id: &str) {
        let kept = ws.meta.of(RefKind::Model, id).and_then(|m| m.bone_maps.get(&self.source)).cloned();
        if self.map.as_ref().is_none_or(|m| m.0 != kept) {
            self.map = Some((kept, ws.bone_map(id, &self.source)));
            self.shown = None;
        }
        let Some(clip) = self.clip.clone() else { return };
        if self.shown.as_ref().is_none_or(|s| s.0 != clip) {
            let made = ws.clip_carried(id, &self.source, &clip);
            self.shown = Some((clip, made.as_ref().map(|_| ()).map_err(String::clone)));
            self.own.given = made.ok();
        }
    }

    /// Bone `bone` of this model is marked, its row brought into view.
    pub fn pick(&mut self, bone: &str) {
        (self.bone, self.reveal) = (Some(bone.to_string()), true);
    }

    fn partner(&self, bone: &str) -> Option<&str> {
        self.map.as_ref()?.1.as_ref().ok()?.of(bone)
    }

    /// `carry=SOURCE|- paired=N/N on=CLIP@S ticked=CLIP:ANIM,…` for scripts (`carry=- for=ANIM|- from=project|library|file [listed=N]`
    /// while nothing is picked).
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        if self.source.is_empty() {
            let listed = if self.place == Place::Library { format!(" listed={}", self.offered.as_ref().map_or(0, Vec::len)) } else { String::new() };
            return format!("carry=- for={} from={}{listed}", self.wanted.as_deref().unwrap_or("-"), format!("{:?}", self.place).to_lowercase());
        }
        let paired = ws.bone_map(id, &self.source).map_or(0, |m| m.paired());
        let all = ws.carry_bones(id, &self.source).map_or(0, |b| b.0.len());
        let ticked: Vec<String> = self.ticks.iter().map(|(c, a)| if a.is_empty() { c.clone() } else { format!("{c}:{a}") }).collect();
        format!("carry={} paired={paired}/{all} on={}@{:.2} ticked={}", self.source, self.clip.as_deref().unwrap_or("-"), self.time, if ticked.is_empty() { "-".into() } else { ticked.join(",") })
    }

    /// The script's words while the window is open: `carryclip CLIP [SECONDS]` (shown on both, stopped there), `carryturn YAW ELEVATION`,
    /// `carrytick CLIP [ANIM|-]`, `carryreplace on|off`.
    pub fn word(&mut self, ws: &Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let clips = ws.carry_clips_of(&self.source);
        let known = |c: &str| clips.iter().find(|k| k.0 == c).ok_or_else(|| format!("no clip {c} (there are {})", clips.iter().map(|k| k.0.as_str()).collect::<Vec<_>>().join(", ")));
        match arg(0) {
            "carryclip" => {
                let seconds = known(arg(1))?.1;
                self.show_clip(Some(arg(1).to_string()));
                self.playing = false;
                if !arg(2).is_empty() {
                    self.time = arg(2).parse::<f32>().ok().filter(|t| t.is_finite()).ok_or("carryclip CLIP [SECONDS]")?.clamp(0.0, seconds);
                }
            }
            "carryturn" => {
                let n = |i: usize| arg(i).parse::<f32>().ok().filter(|v| v.is_finite()).ok_or("carryturn YAW ELEVATION");
                (self.own.orbit.yaw, self.own.orbit.elevation) = (n(1)?, n(2)?.clamp(-90.0, 90.0));
                self.theirs.orbit = self.own.orbit;
            }
            "carrytick" => {
                known(arg(1))?;
                if self.ticks.remove(arg(1)).is_none() || !arg(2).is_empty() {
                    self.ticks.insert(arg(1).to_string(), Some(arg(2)).filter(|a| *a != "-").unwrap_or_default().to_string());
                }
            }
            "carryreplace" => self.replace = arg(1) != "off",
            other => return Err(format!("{other}: carryclip, carryturn, carrytick, carryreplace")),
        }
        Ok(())
    }

    /// What is ticked, carried over.
    pub fn carry(&self, ws: &mut Workspace, id: &str) -> Result<String, String> {
        let clips: Vec<Carried> = self.ticks.iter().map(|(c, a)| Carried { clip: c.clone(), name: None, plays: Some(a.clone()).filter(|a| !a.is_empty()) }).collect();
        ws.carry_clips(id, &self.source, &clips, self.replace)
    }

    /// The window over the page of model `id`. Some once it is closed: with what was done.
    pub fn show(&mut self, ctx: &egui::Context, ws: &mut Workspace, rs: Option<&RenderState>, id: &str) -> Option<String> {
        let mut open = true;
        let mut done = None;
        let title = format!("Carry clips over to {}", ws.project.db.model(id).map_or(id, |m| m.label()));
        // (In the middle to begin with, then where it is moved to.)
        let size = egui::vec2(1010.0, 640.0);
        let at = (ctx.content_rect().center() - size / 2.0).max(ctx.content_rect().min);
        egui::Window::new(title).id(egui::Id::unique(("carry clips over", id))).open(&mut open).collapsible(false).resizable(true).default_size(size).default_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
            self.hold(ws);
            self.from(ui, ws, rs, id, &mut done);
            if self.source.is_empty() {
                ui.weak("Pick the model whose clips this one is to get. Their skeletons may differ: which bone is which is guessed, and corrected here by hand.");
                if !self.said.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, &self.said);
                }
                if self.place == Place::Library {
                    self.offers(ui, ws, rs, id);
                }
                return;
            }
            self.look_again(ws, id);
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(2.0 * PICTURE.x + 12.0);
                    self.pictures(ui, ws, rs, id);
                    self.clips(ui, ws);
                });
                // (No line between them: one upright takes all the height there is.)
                ui.add_space(8.0);
                ui.vertical(|ui| self.table(ui, ws, id));
            });
            ui.separator();
            ui.horizontal(|ui| {
                let n = self.ticks.len();
                let button = ui.add_enabled(n > 0, egui::Button::new("Carry over")).on_hover_text("The ticked clips become this model's own, in its file of made clips: they can be edited like any made here. Undo takes them back").on_disabled_hover_text("Tick a clip first");
                if button.clicked() {
                    match self.carry(ws, id) {
                        Ok(said) => done = Some(said),
                        Err(e) => self.said = e,
                    }
                }
                ui.checkbox(&mut self.replace, "Replace clips made here").on_hover_text("On: a ticked clip takes the place of the one of its name that was made here or carried over before. Off: it gets a number behind its name");
                if ui.button("Close").clicked() {
                    done = Some(String::new());
                }
                if !self.said.is_empty() {
                    ui.weak(&self.said);
                }
            });
        });
        done.or((!open).then(String::new))
    }

    /// Whose clips: the place they come from, then the model there; the quick way for the same skeleton.
    fn from(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, done: &mut Option<String>) {
        self.lib_pictures.begin_frame(rs);
        ui.horizontal(|ui| {
            ui.label("From");
            for (place, name, help) in Place::ALL {
                if ui.selectable_label(self.place == place, name).on_hover_text(help).clicked() && self.place != place {
                    self.turn_to(ws, place);
                }
            }
            ui.separator();
            let taken = match self.place {
                Place::Project => self.of_the_project(ui, ws, id),
                Place::Library => self.of_the_library(ui, ws, rs),
                Place::File => {
                    let want = || crate::pick::Want::File("3D models", &["glb"]);
                    let picked = crate::pick::browse(ui, crate::pick::Key::CarryFile, "Browse…", "A .glb with a skeleton and clips: a Mixamo or Meshy animation, with or without its figure", want, self.file.clone());
                    if !self.source.is_empty() {
                        ui.label(ws.carry_said(&self.source));
                        self.counted(ui, ws);
                    }
                    picked.map_or(Ok(()), |f| self.take_from_file(ws, id, &f))
                }
            };
            if let Err(e) = taken {
                self.said = e;
            }
            if self.source.is_empty() {
                return;
            }
            if ws.same_bones(id, &self.source) {
                let r = ui.add_enabled(!self.ticks.is_empty(), egui::Button::new("Share them instead")).on_hover_text("The two skeletons have the same bones: the animations that play the ticked clips there play them here from the same file, fitted as it is read. Nothing is copied, and they can't be edited here").on_disabled_hover_text("Tick a clip first");
                if r.clicked() {
                    let anims: Vec<String> = ws.project.db.model(&self.source).map(|d| d.clips.iter().filter(|c| self.ticks.contains_key(&c.clip)).map(|c| c.anim.clone()).collect()).unwrap_or_default();
                    let said = if anims.is_empty() { Err("no animation plays the ticked clips there: carry them over".to_string()) } else { ws.share_clips(id, &self.source, &anims, true) };
                    match said {
                        Ok(said) => *done = Some(said),
                        Err(e) => self.said = e,
                    }
                }
            }
        });
    }

    /// How many bones and clips the source has.
    fn counted(&self, ui: &mut egui::Ui, ws: &Workspace) {
        if let Some((bones, clips)) = ws.carry_counts(&self.source) {
            ui.weak(format!("{}, {}", editor_core::words::count_of(bones, "bone"), editor_core::words::count_of(clips, "clip")));
        }
    }

    /// The project's models to choose from.
    fn of_the_project(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Result<(), String> {
        let list = ws.carry_sources(id, self.wanted.as_deref());
        let l = ui.label("Clips of");
        let mut pick = None;
        let shown = list.iter().find(|m| m.0 == self.source).map_or("pick a model".to_string(), |m| m.1.clone());
        egui::ComboBox::from_id_salt(("carry from", id)).selected_text(shown).width(220.0).show_ui(ui, |ui| {
            for (mid, name) in &list {
                if ui.selectable_label(self.source == *mid, name).clicked() && self.source != *mid {
                    pick = Some(mid.clone());
                }
            }
        })
        .response
        .labelled_by(l.id);
        self.offered_first(ui);
        pick.map_or(Ok(()), |source| self.take_from(ws, id, &source))
    }

    /// Which models the lists begin with.
    fn offered_first(&self, ui: &mut egui::Ui) {
        if let Some(a) = &self.wanted {
            ui.weak(format!("for {}: those that play it first", anim_label(a)));
        }
    }

    /// The library's model picked, with its picture; before that the field its list is looked through with.
    fn of_the_library(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>) -> Result<(), String> {
        let Some(from) = library_id(&self.source).map(str::to_string) else {
            let l = ui.label("Find");
            ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(180.0)).labelled_by(l.id);
            self.offered_first(ui);
            return Ok(());
        };
        if let Some(t) = rs.and_then(|rs| self.lib_pictures.of(ws, rs, RefKind::Model, &from)) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 22.0), egui::Sense::hover());
            t.paint(ui, rect);
        }
        let name = ws.carry_def(&self.source).map_or(from.clone(), |d| d.label().to_string());
        ui.label(if name == from { name } else { format!("{name} ({from})") });
        self.counted(ui, ws);
        if ui.button("Another model").on_hover_text("Back to the library's list").clicked() {
            self.leave(ws);
        }
        Ok(())
    }

    /// The library's models with clips as cards: a click takes one.
    fn offers(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str) {
        let list = match &self.offered {
            Ok(l) => l,
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                return;
            }
        };
        let find = self.search.trim().to_lowercase();
        let (mut pick, mut any) = (None, false);
        egui::ScrollArea::vertical().id_salt("models of the library").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (mid, name) in list.iter().filter(|(m, n)| m.to_lowercase().contains(&find) || n.to_lowercase().contains(&find)) {
                    any = true;
                    let pics = &mut self.lib_pictures;
                    let twice = list.iter().filter(|m| m.1 == *name).count() > 1;
                    if crate::thumbs::card_with_id(ui, name, mid, twice, false, None, || rs.and_then(|rs| pics.of(ws, rs, RefKind::Model, mid))).clicked() {
                        pick = Some(mid.clone());
                    }
                }
            });
            if !any {
                ui.weak(if find.is_empty() { "The library has no model with clips." } else { "None is called that." });
            }
        });
        if let Some(from) = pick {
            if let Err(e) = self.take_from_library(ws, id, &from) {
                self.said = e;
            }
        }
    }

    /// The two models in the same moment, turned and zoomed together; the clip, *Play* and the time under them.
    fn pictures(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str) {
        let seconds = self.clip.as_ref().and_then(|c| ws.carry_clips_of(&self.source).into_iter().find(|k| k.0 == *c)).map_or(0.0, |k| k.1);
        let now = ui.input(|i| i.time);
        self.playing &= seconds > 0.0;
        if self.playing {
            self.time = (self.time + self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1) as f32)) % seconds;
            ui.ctx().request_repaint();
        }
        self.last = Some(now);
        self.time = self.time.clamp(0.0, seconds);
        let source = self.source.clone();
        let look = |id: &str| Appearance { model: id.to_string(), ..Default::default() };
        let theirs = self.bone.as_deref().and_then(|b| self.partner(b)).map(str::to_string);
        (self.own.bone, self.theirs.bone) = (self.bone.clone(), theirs.clone());
        (self.own.time, self.theirs.time) = (self.time, self.time);
        self.theirs.clip = self.clip.clone();
        let was = self.own.orbit;
        ui.horizontal_top(|ui| {
            for (view, key, title) in [(&mut self.theirs, source.as_str(), "There"), (&mut self.own, id, "Here")] {
                let (ws, id) = ws.carry_look(key);
                let id = id.as_str();
                ui.vertical(|ui| {
                    let name = ws.project.db.model(id).map_or(id, |m| m.label()).to_string();
                    ui.label(egui::RichText::new(format!("{title}: {name}")).strong());
                    view.picture(ui, ws, rs, id, &look(id));
                });
            }
        });
        if self.own.orbit != was {
            self.theirs.orbit = self.own.orbit;
        } else {
            self.own.orbit = self.theirs.orbit;
        }
        if self.own.bone != self.bone {
            self.bone = self.own.bone.clone();
            self.reveal = self.bone.is_some();
        } else if self.theirs.bone != theirs {
            // (Picked over there: the bone here that goes by it.)
            let picked = self.theirs.bone.clone();
            self.bone = picked.and_then(|f| self.map.as_ref()?.1.as_ref().ok()?.0.iter().find(|(_, p)| p.from.as_ref() == Some(&f)).map(|(b, _)| b.clone()));
            self.reveal = self.bone.is_some();
        }
        if let Some((_, Err(e))) = &self.shown {
            ui.colored_label(ui.visuals().warn_fg_color, e);
        }
        ui.horizontal(|ui| {
            let (text, name) = if self.playing { ("Pause", "Pause both") } else { ("Play", "Play both") };
            let r = ui.add_enabled(seconds > 0.0, egui::Button::new(text));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, seconds > 0.0, name));
            if r.clicked() {
                (self.playing, self.last) = (!self.playing, None);
            }
            ui.spacing_mut().slider_width = 2.0 * PICTURE.x - 180.0;
            let r = ui.add_enabled(seconds > 0.0, egui::Slider::new(&mut self.time, 0.0..=seconds.max(0.01)).fixed_decimals(2).suffix(" s"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, seconds > 0.0, "The moment of both"));
            if r.dragged() || r.changed() && !self.playing {
                self.playing = false;
            }
        });
        ui.weak("Drag a picture to turn both, the wheel zooms; a click picks a bone and its row.");
    }

    /// The source's clips: a click on one shows it; ticked it is carried, and an animation can be given it.
    fn clips(&mut self, ui: &mut egui::Ui, ws: &Workspace) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Clips to carry over").strong());
        let mut show = None;
        egui::ScrollArea::vertical().id_salt("clips to carry").max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
            for (clip, seconds, plays) in ws.carry_clips_of(&self.source) {
                ui.horizontal(|ui| {
                    let mut on = self.ticks.contains_key(&clip);
                    let r = ui.checkbox(&mut on, "");
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Carry {clip}")));
                    if r.changed() {
                        if on {
                            self.ticks.insert(clip.clone(), String::new());
                            show = Some(clip.clone());
                        } else {
                            self.ticks.remove(&clip);
                        }
                    }
                    // (A file says nothing of it: what its name sounds like.)
                    let how = if self.place == Place::File { "by its name" } else { "there" };
                    let there = plays.map_or(String::new(), |a| format!(", {} {how}", anim_label(&a)));
                    if ui.selectable_label(self.clip.as_ref() == Some(&clip), format!("{clip} ({seconds:.2} s{there})")).clicked() {
                        show = Some(clip.clone());
                    }
                    if let Some(anim) = self.ticks.get_mut(&clip) {
                        let text = if anim.is_empty() { "played by none yet".to_string() } else { format!("played by {}", anim_label(anim)) };
                        egui::ComboBox::from_id_salt(("carried plays", &clip)).selected_text(text).width(150.0).show_ui(ui, |ui| {
                            if ui.selectable_label(anim.is_empty(), "none yet").clicked() {
                                anim.clear();
                            }
                            for a in BASE.into_iter().chain(["die"]).chain(EXTRAS.into_iter().filter(|a| *a != "die")) {
                                if ui.selectable_label(anim == a, anim_label(a)).clicked() {
                                    *anim = a.to_string();
                                }
                            }
                        })
                        .response
                        .on_hover_text("The animation of this model that plays it from then on, as it was made")
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("What plays {clip}")));
                    }
                });
            }
        });
        if let Some(clip) = show {
            self.show_clip(Some(clip));
        }
    }

    /// The map: a row a bone of this model, its partner to pick, how it was found.
    fn table(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) {
        let map = match self.map.as_ref().map(|m| m.1.clone()) {
            Some(Ok(m)) => m,
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().warn_fg_color, e);
                return;
            }
            None => return,
        };
        let Ok((own, theirs)) = ws.carry_bones(id, &self.source) else { return };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Which bone is which").strong());
            ui.weak(format!("{} of {} have a partner", map.paired(), own.len()));
            if ui.small_button("Guess again").on_hover_text("What was set by hand between these two models is let go of").clicked() {
                self.said = ws.bone_map_guess(id, &self.source).map_or_else(|e| e, |m| format!("{} bones found a partner", m.paired()));
            }
        });
        ui.weak("A bone without a partner keeps its rest pose.");
        let mut set: Option<(String, Option<String>)> = None;
        egui::ScrollArea::vertical().id_salt("which bone is which").max_height(470.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new(("bone map", id)).num_columns(3).striped(true).show(ui, |ui| {
                for (bone, deep) in &own {
                    let picked = self.bone.as_ref() == Some(bone);
                    let label = ui.horizontal(|ui| {
                        ui.add_space(6.0 * *deep as f32);
                        ui.selectable_label(picked, bone)
                    })
                    .inner;
                    if picked && std::mem::take(&mut self.reveal) {
                        label.scroll_to_me(Some(egui::Align::Center));
                    }
                    if label.clicked() {
                        self.bone = (!picked).then(|| bone.clone());
                    }
                    let from = map.of(bone);
                    egui::ComboBox::from_id_salt(("partner of", bone)).selected_text(from.unwrap_or("unmapped")).width(150.0).height(300.0).show_ui(ui, |ui| {
                        if ui.selectable_label(from.is_none(), "unmapped").clicked() {
                            set = Some((bone.clone(), None));
                        }
                        for (f, _) in &theirs {
                            if ui.selectable_label(from == Some(f), f).clicked() {
                                set = Some((bone.clone(), Some(f.clone())));
                            }
                        }
                    })
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Partner of {bone}")));
                    ui.weak(map.0.get(bone).map_or("", |p| p.how.said()));
                    ui.end_row();
                }
            });
        });
        if let Some((bone, from)) = set {
            self.said = ws.bone_map_set(id, &self.source, &bone, from.as_deref()).unwrap_or_else(|e| e);
            self.bone = Some(bone);
        }
    }
}
