//! The Library tab: what the asset library holds, with pictures, by kind, searched and filtered
//! (pack, licence, tags: the packs' and the creator's own); what is ticked is added to the
//! project with everything it needs (a character's model, a prop's pictures and sounds, the
//! script functions its events call). An asset looked at closely shows a large picture (a
//! figure turning, a sound to play), its pack, licence and credit line, its tags and what comes
//! along. A picture dragged onto a map puts the asset there (brought into the project first,
//! one step), onto the Project browser brings it in. The other way round a definition's tab
//! sends it to the library.

use std::collections::HashMap;

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use editor_core::library::{LibAsset, LibDetail};
use editor_core::Workspace;
use rustpg2d_engine::library::{AssetRef, KINDS};
use rustpg2d_engine::refactor::RefKind;

#[derive(Default)]
pub struct LibraryPage {
    filter: String,
    /// The kind shown (`None`: every kind).
    kind: Option<RefKind>,
    /// Only what the project doesn't have yet.
    only_new: bool,
    /// Only a pack's (by id; "" = the creator's own), of a licence, with a tag (`None`: any).
    pub pack_filter: Option<String>,
    pub licence_filter: Option<String>,
    pub tag_filter: Option<String>,
    pub ticked: Vec<AssetRef>,
    /// What the last *Add* said.
    pub said: Option<Result<String, String>>,
    /// The packs and sources are shown instead of the assets.
    pub on_packs: bool,
    pub packs: crate::packspage::PacksPage,
    /// *Send to library* waiting for an answer: the library has some of it in another version.
    pub sending: Option<Sending>,
    /// The asset looked at closely, beside the list.
    pub detail: Option<AssetRef>,
    detail_of: Option<LibDetail>,
    /// A tag typed for what is ticked, and for the asset looked at.
    tag_text: String,
    detail_tag: String,
    /// What the library holds (read again when it changed).
    list: Option<Vec<LibAsset>>,
    /// Pictures of its assets (the window only).
    pics: Option<LibPictures>,
}

/// What is dragged out of the Library tab: an asset of the library (kind and id). A map puts it
/// down there and the Project browser brings it in; either brings it into the project first,
/// with what it needs, as one step.
#[derive(Clone, Debug, PartialEq)]
pub struct FromLibrary(pub RefKind, pub String);

/// "Owlbear  (owlbear)", or the id when it has no other name.
fn label_of(a: &LibAsset) -> String {
    if a.name.is_empty() || a.name == a.id {
        a.id.clone()
    } else {
        format!("{}  ({})", a.name, a.id)
    }
}

/// Pictures of the library's assets, made only for what is on screen: the library as a
/// workspace of its own whose sheets and ground are read when one is first shown; a figure
/// (characters, models, races) and a structure each from a small workspace of its own
/// (`Workspace::library_look`), at most one made a frame and the ones not shown for a while
/// given back. Sounds of the library are played from here too.
pub struct LibPictures {
    ws: Box<Workspace>,
    thumbs: crate::thumbs::Thumbs,
    looks: HashMap<AssetRef, (Box<Workspace>, crate::thumbs::Thumbs, u64)>,
    /// Looks made this frame, and the frame.
    made: u32,
    frame: u64,
    /// The window's pass the frame was begun in: the Library tab and the forms' pickers draw from
    /// the same pictures, begun once a pass.
    pass: u64,
    pub sound: crate::artshop::SoundStage,
}

/// Frames a figure's look is kept without being shown.
const KEEP_LOOK: u64 = 900;

impl LibPictures {
    fn new(ws: &mut Workspace) -> Option<LibPictures> {
        let lib = ws.library_pictures()?;
        Some(LibPictures { ws: Box::new(lib), thumbs: Default::default(), looks: HashMap::new(), made: 0, frame: 0, pass: u64::MAX, sound: Default::default() })
    }

    fn begin_frame(&mut self, rs: &RenderState, pass: u64) {
        if self.pass == pass {
            return;
        }
        self.pass = pass;
        self.frame += 1;
        self.made = 0;
        self.thumbs.begin_frame(&self.ws, rs);
        let frame = self.frame;
        let old: Vec<AssetRef> = self.looks.iter().filter(|(_, l)| frame - l.2 > KEEP_LOOK).map(|(k, _)| k.clone()).collect();
        for key in old {
            if let Some((_, mut thumbs, _)) = self.looks.remove(&key) {
                thumbs.free(rs);
            }
        }
        for (ws, thumbs, _) in self.looks.values_mut() {
            thumbs.begin_frame(ws, rs);
        }
    }

    /// Gives every picture back (the library changed, or the tab went).
    fn free(mut self, rs: &RenderState) {
        self.sound.stop();
        self.thumbs.free(rs);
        for (_, (_, mut thumbs, _)) in self.looks.drain() {
            thumbs.free(rs);
        }
    }

    /// The small workspace a figure or a structure is drawn from (made when first asked for, one
    /// a frame).
    fn look(&mut self, main: &Workspace, kind: RefKind, id: &str) -> Option<&mut (Box<Workspace>, crate::thumbs::Thumbs, u64)> {
        let key = (kind, id.to_string());
        if !self.looks.contains_key(&key) {
            if self.made > 0 {
                return None;
            }
            self.made += 1;
            // (The library is read: these pictures were made from it.)
            let look = main.library_look_of(kind, id)?;
            self.looks.insert(key.clone(), (Box::new(look), Default::default(), self.frame));
        }
        let l = self.looks.get_mut(&key)?;
        l.2 = self.frame;
        Some(l)
    }

    /// The picture of an asset of the library (`None`: none, or not made yet).
    pub fn of(&mut self, main: &Workspace, rs: &RenderState, kind: RefKind, id: &str) -> Option<crate::thumbs::Thumb> {
        if !crate::thumbs::has_pictures(kind) {
            return None;
        }
        if self.ws.picture_ready(kind, id) {
            return self.thumbs.of(&self.ws, rs, kind, id);
        }
        let frame = self.frame;
        let l = self.look(main, kind, id)?;
        l.2 = frame;
        l.1.of(&l.0, rs, kind, id)
    }

    /// The large picture: a figure turns (a facing a second, idling), anything else as in the list.
    fn large(&mut self, main: &Workspace, rs: &RenderState, kind: RefKind, id: &str, time: f32) -> Option<crate::thumbs::Thumb> {
        use rustpg2d_engine::entity::Facing;
        if !matches!(kind, RefKind::Character | RefKind::Model | RefKind::Race) {
            return self.of(main, rs, kind, id);
        }
        let l = self.look(main, kind, id)?;
        let db = &l.0.project.db;
        let look = match kind {
            RefKind::Character => db.character(id)?.appearance.clone(),
            RefKind::Model => rustpg2d_engine::defs::Appearance { model: id.to_string(), ..Default::default() },
            _ => {
                let r = db.race(id)?;
                rustpg2d_engine::defs::Appearance { model: r.bodies_male.first().or(r.bodies_female.first())?.clone(), ..Default::default() }
            }
        };
        let look = l.0.assets.models.look_of(&look);
        let facing = [Facing::Down, Facing::Right, Facing::Up, Facing::Left][(time as usize) % 4];
        let gear = rustpg2d_engine::render::model::Gear::default();
        let req = rustpg2d_engine::render::model::PoseReq { look: &look, gear: &gear, anim: "idle", time, once: false, facing, turn: 0, bust: false };
        l.1.pose(&l.0, rs, &req).map(|p| p.thumb)
    }
}

/// *Send to library* asked first.
pub struct Sending {
    /// What is sent (what it needs goes along).
    pub assets: Vec<AssetRef>,
    /// Of those and what they need, what the library has under the same id with other content.
    pub differing: Vec<AssetRef>,
}

/// "item axe, sprite sheet items" (the first few, and how many more).
fn names(v: &[AssetRef]) -> String {
    let shown: Vec<String> = v.iter().take(8).map(|(k, id)| format!("{} {id}", k.label().to_lowercase())).collect();
    format!("{}{}", shown.join(", "), if v.len() > 8 { format!(" and {} more", v.len() - 8) } else { String::new() })
}

impl LibraryPage {
    /// `assets=N shown=N|- ticked=N detail=KIND:ID|- filters=pack:ID,licence:L,tag:T|- figures=N
    /// said=… asking=KIND:ID,…|-` for the script's `status` (`shown`: what the list shows now,
    /// `-` before it was drawn; `figures`: the small workspaces figures are drawn from; `asking`:
    /// what the *Send to library* window asks about).
    pub fn status(&self, ws: &Workspace) -> String {
        let n: usize = ws.lib.lib.as_ref().map_or(0, |lib| KINDS.iter().map(|k| editor_core::defs::list(&lib.db, *k).len()).sum());
        let asking = self.sending.as_ref().map_or("-".to_string(), |s| s.differing.iter().map(|(k, id)| format!("{}:{id}", k.name())).collect::<Vec<_>>().join(","));
        let said = match &self.said {
            None => "-".to_string(),
            Some(Ok(m)) => m.chars().take(80).collect(),
            Some(Err(e)) => format!("failed: {}", e.chars().take(80).collect::<String>()),
        };
        let detail = self.detail.as_ref().map_or("-".to_string(), |(k, id)| format!("{}:{id}", k.name()));
        let filters = [("pack", &self.pack_filter), ("licence", &self.licence_filter), ("tag", &self.tag_filter)].iter().filter_map(|(w, f)| f.as_ref().map(|v| format!("{w}:{}", if v.is_empty() { "-" } else { v.as_str() }).replace(' ', "_"))).collect::<Vec<_>>().join(",");
        let shown = self.list.as_ref().map_or("-".to_string(), |l| self.rows(l, ws).len().to_string());
        let pictures = self.pics.as_ref().map_or(0, |p| p.looks.len());
        format!("assets={n} shown={shown} ticked={} detail={detail} filters={} figures={pictures} said={said} asking={asking}", self.ticked.len(), if filters.is_empty() { "-" } else { filters.as_str() })
    }

    /// *Send to library* of `assets` (a definition's button): sent at once when the library has
    /// none of them, or of what they need, in another version (what it has as it is is skipped);
    /// else the window asks first whether they replace the library's or come in as copies.
    pub fn send(&mut self, ws: &mut Workspace, assets: Vec<AssetRef>) {
        match ws.library_differing(&assets) {
            Ok(differing) if differing.is_empty() => self.sent(ws, &assets, false),
            Ok(differing) => self.sending = Some(Sending { assets, differing }),
            Err(e) => {
                ws.set_status(format!("Not sent: {e:#}"));
                crate::toasts::refuse(format!("Not sent: {e:#}"));
            }
        }
    }

    /// The window's answer: `Some(true)` = *Replace them*, `Some(false)` = *Add as copies*,
    /// `None` = *Cancel*.
    pub fn answer_send(&mut self, ws: &mut Workspace, replace: Option<bool>) {
        let Some(s) = self.sending.take() else { return };
        match replace {
            Some(replace) => self.sent(ws, &s.assets, replace),
            None => ws.set_status("Nothing was sent to the library"),
        }
    }

    fn sent(&mut self, ws: &mut Workspace, assets: &[AssetRef], replace: bool) {
        match ws.send_to_library(assets, replace) {
            Ok(m) => {
                crate::toasts::say(m.lines().next().unwrap_or_default());
                ws.set_status(m);
            }
            Err(e) => {
                crate::toasts::refuse(format!("Not sent: {e:#}"));
                ws.set_status(format!("Not sent: {e:#}"));
            }
        }
    }

    /// The *Send to library* window, while it asks (every frame, from the window).
    pub fn send_ui(&mut self, ctx: &egui::Context, ws: &mut Workspace) {
        let Some(s) = &self.sending else { return };
        let mut answer = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(None);
        }
        egui::Window::new("Send to library").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -30.0]).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_width(460.0);
            let n = s.differing.len();
            ui.label(format!("The asset library has {} in another version: {}.", if n == 1 { "one of these".to_string() } else { format!("{n} of these") }, names(&s.differing)));
            ui.weak(format!("Sending {} with what {} need{}. What the library has as it is, is skipped.", names(&s.assets), if s.assets.len() == 1 { "it" } else { "they" }, if s.assets.len() == 1 { "s" } else { "" }));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(egui::RichText::new("Replace them").strong()).on_hover_text("The library's versions are overwritten by the project's (what is overwritten is copied beside the library first)").clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Add as copies").on_hover_text("The project's versions come in beside the library's under new ids (axe_2): both are there").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(None);
                }
            });
        });
        if let Some(a) = answer {
            self.answer_send(ws, a);
        }
    }

    /// Ticks a library asset (the script's `library tick KIND ID`). False when the library has none such.
    pub fn tick(&mut self, ws: &mut Workspace, kind: RefKind, id: &str) -> bool {
        ws.lib.ensure_loaded();
        let there = ws.lib.lib.as_ref().is_some_and(|lib| lib.db.has(kind, id));
        if there && !self.ticked.iter().any(|(k, i)| *k == kind && i == id) {
            self.ticked.push((kind, id.to_string()));
        }
        there
    }

    /// Adds what is ticked to the project (with what it needs), as one step.
    pub fn add(&mut self, ws: &mut Workspace) {
        if self.ticked.is_empty() {
            return;
        }
        let n = self.ticked.len();
        ws.begin(&if n == 1 { format!("Add {} from the library", self.ticked[0].1) } else { format!("Add {n} from the library") });
        let r = ws.library_to_project(&self.ticked).map_err(|e| format!("{e:#}"));
        ws.set_status(match &r {
            Ok(m) => m.clone(),
            Err(e) => format!("Not added: {e}"),
        });
        match &r {
            Ok(m) => crate::toasts::say(m),
            Err(e) => crate::toasts::refuse(format!("Not added: {e}")),
        }
        if r.is_ok() {
            self.ticked.clear();
            ws.refresh_refs();
            ws.stale = true;
        }
        self.said = Some(r);
    }

    /// The tab. Returns a definition of the project to open (one that was added, clicked).
    /// `rs`: the window's graphics (`None` in tests: no pictures).
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>) -> Option<AssetRef> {
        ws.lib.ensure_loaded();
        let mut open = None;
        // Its two sides: what it holds, and the packs that came in (with where more come from).
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.on_packs, false, "Assets").on_hover_text("Everything the library holds, to add to the project");
            ui.selectable_value(&mut self.on_packs, true, "Packs and sources").on_hover_text("The packs installed, a pack file to install, the places packs are offered at");
        });
        ui.separator();
        if self.on_packs {
            if let Some(e) = &ws.lib.error {
                ui.colored_label(ui.visuals().error_fg_color, e.as_str());
                return None;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.packs.show(ui, ws));
            return None;
        }
        // (A job of the packs side ends while the assets are shown.)
        self.packs.poll(ws);
        if self.packs.busy() {
            ui.weak("A pack is being read or installed beside the window: Packs and sources says how far it is.");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        if let Some(e) = &ws.lib.error {
            ui.colored_label(ui.visuals().error_fg_color, e.as_str());
            return None;
        }
        ws.lib.lib.as_ref()?;
        // What the library holds, read again when it changed.
        if std::mem::take(&mut ws.lib.tex_dirty) || self.list.is_none() {
            self.list = Some(ws.library_assets());
            self.detail_of = None;
            if let (Some(p), Some(rs)) = (self.pics.take(), rs) {
                p.free(rs);
            }
        }
        let list = self.list.clone().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Asset library").strong());
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search").desired_width(200.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the library"));
            ui.checkbox(&mut self.only_new, "Only what the project doesn't have");
        });
        let root = ws.lib.lib.as_ref().map(|l| crate::shell::said_path(&l.root)).unwrap_or_default();
        ui.weak(format!("{root}. What you add comes with what it needs: a character's model, a prop's pictures and sounds, the script functions its events call. Drag a picture onto a map to put it there."));
        // The kinds, with how many of each there are.
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.kind.is_none(), format!("All ({})", list.len())).clicked() {
                self.kind = None;
            }
            for kind in KINDS {
                let n = list.iter().filter(|a| a.kind == kind).count();
                if n > 0 && ui.selectable_label(self.kind == Some(kind), format!("{} ({n})", crate::shell::plural(kind.label()))).clicked() {
                    self.kind = Some(kind);
                }
            }
        });
        self.filters_ui(ui, &list);
        ui.separator();
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            let n = self.ticked.len();
            add = ui.add_enabled(n > 0, egui::Button::new(egui::RichText::new(if n == 0 { "Add to the project".to_string() } else { format!("Add {n} to the project") }).strong())).on_disabled_hover_text("Tick what you want first").clicked();
            if n > 0 && ui.button("Untick all").clicked() {
                self.ticked.clear();
            }
            if n > 0 {
                // The creator's own tags on what is ticked.
                ui.add(egui::TextEdit::singleline(&mut self.tag_text).hint_text("A tag").desired_width(110.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tag of the ticked"));
                if ui.add_enabled(!self.tag_text.trim().is_empty(), egui::Button::new("Tag them")).on_hover_text("Your own tag on what is ticked, to find it again with the tag filter").clicked() {
                    let tag = std::mem::take(&mut self.tag_text);
                    self.said = Some(ws.library_tag(&self.ticked, &tag, true).map(|()| format!("Tagged {} as {}", editor_core::words::count_of(n, "asset"), tag.trim())));
                }
            }
            match &self.said {
                Some(Ok(m)) => ui.colored_label(crate::prefs::ok_color(ui), m.as_str()),
                Some(Err(e)) => ui.colored_label(ui.visuals().error_fg_color, format!("Not added: {e}")),
                None => ui.label(""),
            };
        });
        // An asset looked at closely: beside the list.
        if self.detail.is_some() {
            egui::Panel::right(egui::Id::unique("library asset")).default_size(300.0).resizable(true).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("library asset detail").show(ui, |ui| {
                    if let Some(a) = self.detail_ui(ui, ws, rs) {
                        open = Some(a);
                    }
                });
            });
        }
        let rows = self.rows(&list, ws);
        let pass = ui.ctx().cumulative_pass_nr();
        if let (Some(rs), Some(p)) = (rs, self.pictures(ws)) {
            p.begin_frame(rs, pass);
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if rows.is_empty() {
                ui.weak("Nothing fits.");
            }
            let mut shown_kind = None;
            let mut of_kind = 0;
            for a in rows.iter() {
                if shown_kind != Some(a.kind) {
                    shown_kind = Some(a.kind);
                    of_kind = 0;
                    if self.kind.is_none() {
                        ui.add_space(4.0);
                        ui.weak(format!("{} ({})", crate::shell::plural(a.kind.label()), rows.iter().filter(|r| r.kind == a.kind).count()));
                    }
                }
                of_kind += 1;
                // (A long kind is cut: searching finds the rest.)
                if of_kind > 400 {
                    if of_kind == 401 {
                        ui.weak(format!("… and {} more: search for them.", rows.iter().filter(|r| r.kind == a.kind).count() - 400));
                    }
                    continue;
                }
                let has = ws.project.db.has(a.kind, &a.id);
                ui.horizontal(|ui| {
                    // Its picture: a click looks at it closely, a drag takes it onto a map or the Project browser.
                    let r = self.picture_box(ui, ws, rs, a, 36.0);
                    if r.clicked() {
                        self.detail = Some((a.kind, a.id.clone()));
                    }
                    let mut on = self.ticked.iter().any(|(k, i)| *k == a.kind && *i == a.id);
                    if ui.checkbox(&mut on, label_of(a)).changed() {
                        if on {
                            self.ticked.push((a.kind, a.id.clone()));
                        } else {
                            self.ticked.retain(|(k, i)| !(*k == a.kind && *i == a.id));
                        }
                    }
                    if let Some((_, title)) = &a.pack {
                        ui.weak(format!("· {title}"));
                    }
                    if has && ui.link("in the project").on_hover_text("Open the project's one. Adding it again leaves the project's as it is.").clicked() {
                        open = Some((a.kind, a.id.clone()));
                    }
                });
            }
        });
        if add {
            self.add(ws);
        }
        open
    }

    /// What the list shows of `list`: of the kind picked, searched, filtered.
    fn rows<'a>(&self, list: &'a [LibAsset], ws: &Workspace) -> Vec<&'a LibAsset> {
        let f = self.filter.trim().to_lowercase();
        list.iter()
            .filter(|a| self.kind.is_none_or(|k| k == a.kind))
            .filter(|a| f.is_empty() || a.id.to_lowercase().contains(&f) || a.name.to_lowercase().contains(&f) || a.tags.iter().any(|t| t.to_lowercase().contains(&f)))
            .filter(|a| !(self.only_new && ws.project.db.has(a.kind, &a.id)))
            .filter(|a| self.pack_filter.as_ref().is_none_or(|p| a.pack.as_ref().map_or(p.is_empty(), |(id, _)| id == p)))
            .filter(|a| self.licence_filter.as_ref().is_none_or(|l| a.licence == *l))
            .filter(|a| self.tag_filter.as_ref().is_none_or(|t| a.tags.iter().any(|x| x.eq_ignore_ascii_case(t))))
            .collect()
    }

    /// The script's words: `look KIND ID` (looked at closely; `look -` closes it), `filter
    /// pack|licence|tag VALUE…|-` (`pack own` = the creator's own), `search TEXT…|-`, `tag KIND
    /// ID TAG… [off]` (the creator's own tag), `kind KIND|-`.
    pub fn word(&mut self, ws: &mut Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let rest = |i: usize| args.get(i..).unwrap_or_default().join(" ");
        // (The words are about the assets: that side is shown.)
        self.on_packs = false;
        match arg(0) {
            "look" if arg(1) == "-" => self.detail = None,
            "look" => {
                let kind = RefKind::parse(arg(1)).ok_or("look KIND ID")?;
                ws.lib.ensure_loaded();
                if !ws.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, arg(2))) {
                    return Err(format!("the library has no {} {}", arg(1), arg(2)));
                }
                self.detail = Some((kind, arg(2).to_string()));
            }
            "filter" => {
                let value = (rest(2) != "-").then(|| rest(2));
                match arg(1) {
                    "pack" => self.pack_filter = value.map(|v| if v == "own" { String::new() } else { v }),
                    "licence" | "license" => self.licence_filter = value.map(|v| if v == "none" { String::new() } else { v }),
                    "tag" => self.tag_filter = value,
                    _ => return Err("filter pack|licence|tag VALUE|-".into()),
                }
            }
            "search" => self.filter = if rest(1) == "-" { String::new() } else { rest(1) },
            "kind" => self.kind = if arg(1) == "-" { None } else { Some(RefKind::parse(arg(1)).ok_or("kind KIND|-")?) },
            "tag" => {
                let kind = RefKind::parse(arg(1)).ok_or("tag KIND ID TAG [off]")?;
                let off = args.last().is_some_and(|w| w == "off");
                let words = &args[3.min(args.len())..args.len() - usize::from(off)];
                ws.library_tag(&[(kind, arg(2).to_string())], &words.join(" "), !off)?;
            }
            other => return Err(format!("library {other}: tick, add, send, look, filter, search, kind, tag")),
        }
        self.list = None;
        Ok(())
    }

    /// The pack, licence and tag filters (each "any" at first), from what the library holds.
    fn filters_ui(&mut self, ui: &mut egui::Ui, list: &[LibAsset]) {
        let mut packs: Vec<(String, String)> = list.iter().filter_map(|a| a.pack.clone()).collect();
        packs.sort_by_key(|p| p.1.to_lowercase());
        packs.dedup();
        let own = list.iter().any(|a| a.pack.is_none());
        let mut licences: Vec<String> = list.iter().map(|a| a.licence.clone()).collect();
        licences.sort();
        licences.dedup();
        let mut tags: Vec<String> = list.iter().flat_map(|a| a.tags.iter().cloned()).collect();
        tags.sort_by_key(|t| t.to_lowercase());
        tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        ui.horizontal_wrapped(|ui| {
            let pack_text = match &self.pack_filter {
                None => "Any pack".to_string(),
                Some(p) if p.is_empty() => "Your own".to_string(),
                Some(p) => packs.iter().find(|x| x.0 == *p).map_or(p.clone(), |x| x.1.clone()),
            };
            egui::ComboBox::from_label("Pack").selected_text(pack_text).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.pack_filter, None, "Any pack");
                if own {
                    ui.selectable_value(&mut self.pack_filter, Some(String::new()), "Your own").on_hover_text("What you sent to the library from a project: no pack's");
                }
                for (id, title) in &packs {
                    ui.selectable_value(&mut self.pack_filter, Some(id.clone()), title);
                }
            });
            let licence_text = match &self.licence_filter {
                None => "Any licence".to_string(),
                Some(l) if l.is_empty() => "None said".to_string(),
                Some(l) => l.clone(),
            };
            egui::ComboBox::from_label("Licence").selected_text(licence_text).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.licence_filter, None, "Any licence");
                for l in &licences {
                    ui.selectable_value(&mut self.licence_filter, Some(l.clone()), if l.is_empty() { "None said" } else { l.as_str() });
                }
            });
            let tag_text = self.tag_filter.clone().unwrap_or_else(|| "Any tag".to_string());
            egui::ComboBox::from_label("Tag").selected_text(tag_text).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.tag_filter, None, "Any tag");
                for t in &tags {
                    ui.selectable_value(&mut self.tag_filter, Some(t.clone()), t);
                }
            });
            if (self.pack_filter.is_some() || self.licence_filter.is_some() || self.tag_filter.is_some()) && ui.small_button("Any").on_hover_text("Shows everything again: any pack, licence and tag").clicked() {
                (self.pack_filter, self.licence_filter, self.tag_filter) = (None, None, None);
            }
        });
    }

    /// The library's pictures (made when first asked for; `None`: no library).
    fn pictures(&mut self, ws: &mut Workspace) -> Option<&mut LibPictures> {
        if self.pics.is_none() {
            self.pics = LibPictures::new(ws);
        }
        self.pics.as_mut()
    }

    /// The library's pictures for the forms' pickers (*From library…*): the Library tab's own,
    /// begun once in the window's pass `pass` (`None`: no library).
    pub fn form_pictures(&mut self, ws: &mut Workspace, rs: &RenderState, pass: u64) -> Option<&mut LibPictures> {
        let p = self.pictures(ws)?;
        p.begin_frame(rs, pass);
        Some(p)
    }

    /// A box of `side` points with the asset's picture (asked for only while it is on screen),
    /// to click (its detail) and drag (onto a map, or the Project browser).
    fn picture_box(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, a: &LibAsset, side: f32) -> egui::Response {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Picture of {}", label_of(a))));
        if let (true, Some(rs)) = (ui.is_rect_visible(rect), rs) {
            ui.painter().rect_filled(rect, 3.0, ui.visuals().faint_bg_color);
            if a.kind == RefKind::Sound {
                crate::thumbs::sound_bars(ui.painter(), rect.shrink(5.0), &a.id, ui.visuals().weak_text_color());
            } else if let Some(t) = self.pictures(ws).and_then(|p| p.of(ws, rs, a.kind, &a.id)) {
                t.paint(ui, rect.shrink(2.0));
            }
        }
        r.dnd_set_drag_payload(FromLibrary(a.kind, a.id.clone()));
        if r.dragged() {
            // (What it is, beside the pointer, while it is carried.)
            if let Some(at) = ui.ctx().pointer_latest_pos() {
                egui::Area::new(egui::Id::unique("library drag")).fixed_pos(at + egui::vec2(14.0, 10.0)).order(egui::Order::Tooltip).interactable(false).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(if editor_core::library::placeable(a.kind) { format!("{}: onto a map, or the Project browser", a.name) } else { format!("{}: onto the Project browser", a.name) });
                    });
                });
            }
        }
        r.on_hover_text(if editor_core::library::placeable(a.kind) { "Click to look at it closely; drag it onto a map to put it there (it comes into the project with what it needs), or onto the Project browser" } else { "Click to look at it closely; drag it onto the Project browser to bring it into the project" })
    }

    /// The asset looked at closely: a large picture, its pack and licence, its tags, what comes
    /// along with it. Returns the project's one to open.
    fn detail_ui(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>) -> Option<AssetRef> {
        let (kind, id) = self.detail.clone()?;
        if self.detail_of.as_ref().is_none_or(|d| d.asset.kind != kind || d.asset.id != id) {
            self.detail_of = ws.library_detail(kind, &id);
        }
        let Some(d) = self.detail_of.clone() else {
            self.detail = None;
            return None;
        };
        let mut open = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&d.asset.name).heading());
            if ui.small_button("Close").clicked() {
                self.detail = None;
            }
        });
        ui.weak(format!("{} {}", kind.label(), d.asset.id));
        // Large: a figure turns, a sound plays (what has no picture shows none).
        let side = ui.available_width().clamp(120.0, 260.0);
        let (rect, r) = ui.allocate_exact_size(if crate::thumbs::has_pictures(kind) { egui::vec2(side, side) } else { egui::vec2(side, 0.0) }, egui::Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("Large picture of {}", d.asset.name)));
        r.dnd_set_drag_payload(FromLibrary(kind, id.clone()));
        if let (Some(rs), true) = (rs, crate::thumbs::has_pictures(kind)) {
            ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            let time = ui.input(|i| i.time) as f32;
            if let Some(t) = self.pictures(ws).and_then(|p| p.large(ws, rs, kind, &id, time)) {
                t.paint(ui, rect.shrink(6.0));
            }
            if matches!(kind, RefKind::Character | RefKind::Model | RefKind::Race) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        if kind == RefKind::Sound {
            if let Some(pics) = self.pictures(ws) {
                pics.sound.listen(ui, &pics.ws, &id);
            }
        }
        ui.add_space(4.0);
        match &d.pack {
            Some(m) => {
                ui.label(format!("From the pack {} {}", m.title, if m.version.is_empty() { String::new() } else { format!("(version {})", m.version) }));
                if !m.author.is_empty() {
                    ui.label(format!("By {}", m.author));
                }
                ui.label(format!("Licence: {}", if m.licence.is_empty() { "none said" } else { m.licence.as_str() }));
                if !m.attribution.is_empty() {
                    ui.weak(format!("Credit line: {}", m.attribution)).on_hover_text("A game that uses it shows this in its credits (the Publishing page offers it)");
                }
                if !m.description.is_empty() {
                    ui.weak(&m.description);
                }
            }
            None => {
                ui.label("Your own: sent to the library from a project.");
            }
        }
        // Tags: the pack's, and the creator's own (which can be taken off).
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Tags:");
            if d.asset.tags.is_empty() {
                ui.weak("none");
            }
            let mut untag = None;
            for t in &d.asset.tags {
                if d.own_tags.iter().any(|o| o.eq_ignore_ascii_case(t)) {
                    if ui.small_button(format!("{t} (take off)")).on_hover_text("Your own tag: takes it off").clicked() {
                        untag = Some(t.clone());
                    }
                } else {
                    ui.weak(t).on_hover_text("The pack's tag");
                }
            }
            if let Some(t) = untag {
                self.said = Some(ws.library_tag(&[(kind, id.clone())], &t, false).map(|()| format!("Took the tag {t} off {}", d.asset.name)));
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.detail_tag).hint_text("A tag of your own").desired_width(140.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "A tag of your own"));
            if ui.add_enabled(!self.detail_tag.trim().is_empty(), egui::Button::new("Add the tag")).clicked() {
                let tag = std::mem::take(&mut self.detail_tag);
                self.said = Some(ws.library_tag(&[(kind, id.clone())], &tag, true).map(|()| format!("Tagged {} as {}", d.asset.name, tag.trim())));
            }
        });
        ui.add_space(4.0);
        if d.needs.is_empty() {
            ui.weak("It needs nothing else.");
        } else {
            ui.label(format!("Comes with what it needs ({}): {}", d.needs.len(), names(&d.needs)));
        }
        if !d.functions.is_empty() {
            ui.weak(format!("Script functions: {}", d.functions.join(", ")));
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if d.in_project {
                if ui.link("In the project: open it").clicked() {
                    open = Some((kind, id.clone()));
                }
            } else if ui.button(egui::RichText::new("Add it to the project").strong()).on_hover_text("With what it needs, as one step").clicked() {
                let ticked = std::mem::replace(&mut self.ticked, vec![(kind, id.clone())]);
                self.add(ws);
                if self.said.as_ref().is_some_and(|r| r.is_err()) {
                    self.ticked = ticked;
                } else {
                    self.ticked = ticked.into_iter().filter(|a| *a != (kind, id.clone())).collect();
                    self.detail_of = None;
                }
            }
        });
        open
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        page: LibraryPage,
        opened: Vec<AssetRef>,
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

    #[test]
    fn a_new_one_starts_as_a_library_asset_under_its_own_name() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-new-from-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        assert!(!ws.project.db.has(RefKind::Character, "owlbear") && ws.project.db.has(RefKind::Prop, "chest"));
        let before = ws.project.db.clone();
        // Looked at before it is taken (the picture *New…* shows of it): the owlbear and what
        // it is drawn with as a small project of its own, read from the library's folder;
        // the project isn't touched.
        let look = ws.library_look(RefKind::Character, "owlbear").expect("the library has an owlbear");
        let model = look.project.db.character("owlbear").unwrap().appearance.model.clone();
        assert!(look.project.db.has(RefKind::Model, &model) && look.project.db.characters.len() == 1);
        assert!(look.project.path(&look.project.db.model(&model).unwrap().file).is_file());
        assert!(ws.library_look(RefKind::Character, "nobody").is_none());
        assert!(ws.project.db == before && !ws.is_dirty());
        // The library's owlbear as "Grumpy": the new character has that name and its own id, the
        // model it is drawn with came along, and the library's own owlbear did not stay.
        let id = ws.make_from_library(RefKind::Character, "owlbear", "Grumpy").unwrap();
        ws.history_frame(None);
        assert_eq!(id, "grumpy");
        let c = ws.project.db.character("grumpy").unwrap().clone();
        assert_eq!(c.name, "Grumpy");
        assert!(ws.project.db.has(RefKind::Model, &c.appearance.model) && !before.has(RefKind::Model, &c.appearance.model));
        assert!(!ws.project.db.has(RefKind::Character, "owlbear"));
        assert_eq!(ws.timeline.done.last().unwrap().label, "New character from the library: Grumpy");
        // One step: undone, the project is as it was.
        ws.undo().unwrap();
        assert!(ws.project.db == before, "undone, nothing of it is left");
        // Called what the library files it under, it is that one (no "owlbear_2" beside nothing).
        assert_eq!(ws.make_from_library(RefKind::Character, "owlbear", "Owlbear").unwrap(), "owlbear");
        ws.history_frame(None);
        assert!(ws.project.db.character("owlbear").is_some() && !ws.project.db.has(RefKind::Character, "owlbear_2"));
        ws.undo().unwrap();
        assert!(ws.project.db == before);
        // Without a name the asset is added as it is.
        assert_eq!(ws.make_from_library(RefKind::Character, "owlbear", "").unwrap(), "owlbear");
        ws.history_frame(None);
        assert!(ws.project.db.has(RefKind::Character, "owlbear"));
        // One the project has already: the new one is a copy, the project's stays; without a
        // name there is nothing to make.
        let id = ws.make_from_library(RefKind::Prop, "chest", "Old chest").unwrap();
        ws.history_frame(None);
        assert_eq!(id, "old_chest");
        assert!(ws.project.db.has(RefKind::Prop, "chest") && ws.project.db.prop("old_chest").is_some_and(|p| p.name == "Old chest"));
        assert!(ws.make_from_library(RefKind::Prop, "chest", "").is_err());
        assert!(ws.make_from_library(RefKind::Prop, "no_such_thing", "X").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_new_gallery_offers_the_library_and_asks_for_one_of_it() {
        use crate::gallery::{self, NewAsset, Outcome};
        struct G {
            state: NewAsset,
            asked: Vec<(RefKind, String, String)>,
        }
        let lists = vec![(RefKind::Prop, vec![("chest".to_string(), "Chest".to_string())])];
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            move |ui, g: &mut G| {
                let library = |kind: RefKind| if kind == RefKind::Prop { vec![("chest".to_string(), "Chest".to_string()), ("anvil".to_string(), "Anvil".to_string())] } else { Vec::new() };
                if let Some(Outcome::FromLibrary { kind, name, from }) = gallery::show(ui.ctx(), &mut g.state, &[("Objects", &[RefKind::Prop])], &lists, &library, None, &mut |_, _| None) {
                    g.asked.push((kind, name, from));
                }
            },
            G { state: NewAsset::of(Some(RefKind::Prop)), asked: Vec::new() },
        );
        h.run();
        h.get_by_label("as one of the asset library (2)").click();
        h.run();
        // What the project has already says so; nothing is asked for before one is picked.
        assert!(h.query_all_by_label("Chest  (chest)  · in the project").next().is_some());
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the library");
        search.focus();
        search.type_text("anv");
        h.run();
        assert!(h.query_all_by_label_contains("Chest").next().is_none());
        h.get_by_label("Anvil  (anvil)").click();
        h.run();
        // Without a name it is added as it is; with one, under that name.
        h.get_by_label("No name: it is added as it is.");
        let name = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        name.focus();
        name.type_text("Old anvil");
        h.run();
        h.get_by_label("Create").click();
        h.run();
        assert_eq!(h.state().asked, [(RefKind::Prop, "Old anvil".to_string(), "anvil".to_string())]);
    }

    #[test]
    fn a_new_project_starts_with_the_basics_of_the_library() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-new-project-{}", std::process::id())).join("my-game");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        let said = ws.start_with_basics("My game").unwrap();
        assert!(said.contains("the hero is the player's character") && said.contains("grass on the map start"), "{said}");
        assert!(!ws.is_dirty(), "everything is saved");
        // Read again from its files: a game that can be played.
        let made = rustpg2d_engine::project::Project::load(&dir).unwrap();
        assert_eq!((made.config.name.as_str(), made.config.player.as_str()), ("My game", "hero"));
        let hero = made.db.character("hero").expect("a hero");
        assert!(made.db.model(&hero.appearance.model).is_some() && hero.max_hp > 0);
        assert_eq!(made.config.creation.body_male, "hero");
        for (kind, id) in editor_core::library::BASICS {
            assert!(made.db.has(kind, id), "the library's {} {id} is missing in the new project (or gone from the starter library)", kind.name());
        }
        let map = rustpg2d_engine::map::io::load(&made.map_path("start")).unwrap();
        let grass = map.materials.iter().position(|m| m == "grass").expect("grass on the first map") as u8 + 1;
        assert_eq!(map.ground.get(100, 100), grass);
        // What the basics need came along: the hero's clothes, the chest's sounds…
        for item in hero.equipment.clothing.iter().map(|s| s.item.as_str()) {
            assert!(made.db.item(item).is_some(), "the hero wears {item}");
        }
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_new_gallery_starts_from_a_dropped_file() {
        use crate::gallery::{self, NewAsset, Outcome};
        struct G {
            state: NewAsset,
            asked: Vec<(RefKind, String, std::path::PathBuf)>,
        }
        let dir = std::env::temp_dir().join(format!("rustpg2d-gallery-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let picture = dir.join("old_oak-tree.png");
        std::fs::write(&picture, rustpg2d_engine::imageio::Rgba::new(8, 8).encode().unwrap()).unwrap();
        assert!(NewAsset::of_file(&dir.join("notes.txt")).is_none(), "what is no art opens nothing");
        // Dropped, a picture is a prop to be, named after its file.
        let state = NewAsset::of_file(&picture).unwrap();
        assert_eq!((state.kind, state.name.as_str(), state.from_file), (Some(RefKind::Prop), "Old oak tree", true));
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, g: &mut G| {
                let library = |_: RefKind| Vec::new();
                if let Some(Outcome::FromFile { kind, name, file }) = gallery::show(ui.ctx(), &mut g.state, &[("Objects", &[RefKind::Prop]), ("Art & sound", &[RefKind::Sheet, RefKind::Sound])], &[], &library, None, &mut |_, _| None) {
                    g.asked.push((kind, name, file));
                }
            },
            G { state, asked: Vec::new() },
        );
        h.run();
        assert!(h.query_all_by_label_contains("A prop with this picture").next().is_some());
        // A picture can't be a sound: that kind says so and makes nothing; as a sheet it can.
        h.get_by_label("Sound").click();
        h.run();
        assert!(h.query_all_by_label_contains("a picture can become a prop or a sprite sheet").next().is_some());
        h.get_by_label("Create").click();
        h.run();
        assert!(h.state().asked.is_empty());
        h.get_by_label("Sprite sheet").click();
        h.run();
        assert!(h.query_all_by_label_contains("A sprite sheet of this picture").next().is_some());
        h.get_by_label("Create").click();
        h.run();
        assert_eq!(h.state().asked, [(RefKind::Sheet, "Old oak tree".to_string(), picture.clone())]);
        // A file that isn't there is said, and nothing is made of it.
        h.state_mut().state.file = dir.join("gone.png").display().to_string();
        h.state_mut().asked.clear();
        h.run();
        h.get_by_label("There is no such file.");
        h.get_by_label("Create").click();
        h.run();
        assert!(h.state().asked.is_empty());
        // Picked in the file dialog instead (here it answers at once): the field holds the
        // file, and a new thing without a name yet is named after it.
        let sound = dir.join("door-creak.ogg");
        std::fs::write(&sound, b"OggS").unwrap();
        h.get_by_label("Sound").click();
        h.state_mut().state.name.clear();
        h.run();
        crate::pick::answer_next(&sound);
        h.get_by_label("Browse…").click();
        h.run();
        h.run();
        assert_eq!((h.state().state.file.as_str(), h.state().state.name.as_str()), (sound.display().to_string().as_str(), "Door creak"));
        h.get_by_label("Create").click();
        h.run();
        assert_eq!(h.state().asked, [(RefKind::Sound, "Door creak".to_string(), sound.clone())]);
        // A dialog closed without a file changes nothing (in a test none opens at all).
        h.state_mut().asked.clear();
        h.get_by_label("Browse…").click();
        h.run();
        h.run();
        assert_eq!(h.state().state.file, sound.display().to_string());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Send to library*: what the library doesn't have goes at once; what it has in another
    /// version is asked about first: replaced, added as copies, or nothing sent.
    #[test]
    fn sending_what_the_library_has_in_another_version_asks_first() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-library-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir.join("game"));
        std::fs::create_dir_all(dir.join("library")).unwrap();
        editor_core::files::create_project(&dir.join("library")).unwrap();
        let mut ws = Workspace::new(dir.join("game"), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&dir.join("library")).unwrap());
        let chest = (RefKind::Prop, "chest".to_string());
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                ui.label(s.ws.status.0.clone());
                s.page.send_ui(ui.ctx(), &mut s.ws);
            },
            State { ws, page: LibraryPage::default(), opened: Vec::new(), dir: dir.clone() },
        );
        // New to the library: sent without a question.
        {
            let s = h.state_mut();
            s.page.send(&mut s.ws, vec![chest.clone()]);
        }
        h.run();
        assert!(h.state().page.sending.is_none() && h.state().ws.lib.lib.as_ref().unwrap().db.prop("chest").is_some());
        assert!(h.query_by_label("Send to library").is_none());
        let name = |h: &Harness<'_, State>, id: &str| h.state().ws.lib.lib.as_ref().unwrap().db.prop(id).map(|p| p.name.clone());
        // Changed in the project: asked; *Cancel* sends nothing.
        let changed = |s: &mut State, to: &str| {
            let mut value = s.ws.def_value(RefKind::Prop, "chest").unwrap();
            value["name"] = to.into();
            s.ws.set_def_value(RefKind::Prop, "chest", value).unwrap();
            s.page.send(&mut s.ws, vec![(RefKind::Prop, "chest".to_string())]);
        };
        changed(h.state_mut(), "Sea chest");
        h.run();
        assert_eq!(h.state().page.sending.as_ref().unwrap().differing, std::slice::from_ref(&chest));
        assert!(h.query_all_by_label_contains("The asset library has one of these in another version: prop chest").next().is_some());
        h.get_by_label("Cancel").click();
        h.run();
        assert!(h.state().page.sending.is_none() && name(&h, "chest").as_deref() == Some("Chest") && name(&h, "chest_2").is_none());
        // *Add as copies*: beside it under a new id.
        changed(h.state_mut(), "Sea chest");
        h.run();
        h.get_by_label("Add as copies").click();
        h.run();
        assert_eq!((name(&h, "chest").as_deref(), name(&h, "chest_2").as_deref()), (Some("Chest"), Some("Sea chest")));
        // *Replace them*: the library's takes the project's version; what it was is kept beside the library.
        changed(h.state_mut(), "Old chest");
        h.run();
        h.get_by_label("Replace them").click();
        h.run();
        assert_eq!(name(&h, "chest").as_deref(), Some("Old chest"));
        assert!(h.state().ws.status.0.contains("Backup of what was replaced"), "{}", h.state().ws.status.0);
        let backup = dir.read_dir().unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("library.bak-")).expect("a copy of what was replaced");
        assert!(std::fs::read_to_string(backup.join("defs/props.ron")).unwrap().contains("\"Chest\""));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_library_asset_is_found_ticked_and_added_with_what_it_needs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        // (The starter library's own folder stands in for the library: it is only read.)
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        assert!(!ws.project.db.has(RefKind::Character, "owlbear"), "the example got an owlbear: pick another library character for this test");
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                if let Some(a) = s.page.show(ui, &mut s.ws, None) {
                    s.opened.push(a);
                }
            },
            State { ws, page: LibraryPage::default(), opened: Vec::new(), dir },
        );
        h.run();
        // Searched: the owlbear, a character the project doesn't have yet.
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the library");
        search.focus();
        search.type_text("owlbear");
        h.run();
        assert!(h.query_all_by_label("in the project").next().is_none());
        // (Its model has the same name: among the characters there is one owlbear.)
        assert_eq!(h.query_all_by_label("Owlbear  (owlbear)").count(), 2);
        h.query_all_by_label_contains("Characters (").next().unwrap().click();
        h.run();
        h.get_by_label("Owlbear  (owlbear)").click();
        h.run();
        assert_eq!(h.state().page.ticked, [(RefKind::Character, "owlbear".to_string())]);
        // Added: the character and the model it is drawn with, as one step.
        h.get_by_label("Add 1 to the project").click();
        h.run();
        let s = h.state();
        assert!(s.page.said.as_ref().is_some_and(|r| r.is_ok()), "{:?}", s.page.said);
        let owlbear = s.ws.project.db.character("owlbear").expect("the owlbear is in the project").clone();
        assert!(!owlbear.appearance.model.is_empty() && s.ws.project.db.has(RefKind::Model, &owlbear.appearance.model));
        assert!(s.page.ticked.is_empty());
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Add owlbear from the library");
        // It says so in the list now, and leads to the project's one.
        h.get_by_label("in the project").click();
        h.run();
        assert_eq!(h.state().opened, [(RefKind::Character, "owlbear".to_string())]);
        // Undone, the project has no owlbear again.
        h.state_mut().ws.undo().unwrap();
        assert!(!h.state().ws.project.db.has(RefKind::Character, "owlbear"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The library's assets filtered by pack, licence and tag (the packs' and the creator's own);
    /// one looked at closely says its pack, licence and credit line and what comes along; a tag
    /// of the creator's own is put on and taken off there.
    #[test]
    fn the_library_is_filtered_by_pack_licence_and_tag_and_an_asset_looked_at_closely() {
        use rustpg2d_engine::packs::PackManifest;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-library-filters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir.join("game"));
        std::fs::create_dir_all(dir.join("library")).unwrap();
        editor_core::files::create_project(&dir.join("library")).unwrap();
        let mut ws = Workspace::new(dir.join("game"), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&dir.join("library")).unwrap());
        // A pack with the chest (a licence, a credit line, a tag), and the barrel sent from the project: the creator's own.
        let manifest = PackManifest { author: "Anna".into(), licence: "CC BY 4.0".into(), attribution: "Chests by Anna".into(), tags: vec!["market".into()], ..PackManifest::new("Market things") };
        let pack = ws.make_pack(&manifest, &[(RefKind::Prop, "chest".into())], &[], Vec::new()).unwrap();
        ws.install_pack_of(&pack, editor_core::packs::SameId::Keep, "").unwrap();
        ws.project_to_library(&[(RefKind::Prop, "barrel".into())], false, false).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1300.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                if let Some(a) = s.page.show(ui, &mut s.ws, None) {
                    s.opened.push(a);
                }
            },
            State { ws, page: LibraryPage::default(), opened: Vec::new(), dir: dir.clone() },
        );
        h.run();
        let shown = |h: &Harness<'_, State>, label: &str| h.query_all_by_label(label).next().is_some();
        assert!(shown(&h, "Chest  (chest)") && shown(&h, "Barrel  (barrel)"));
        // The pack's: only the chest. The creator's own: only the barrel. A tag; a licence.
        let filter = |h: &mut Harness<'_, State>, words: &[&str]| {
            let s = h.state_mut();
            s.page.word(&mut s.ws, &words.iter().map(|w| w.to_string()).collect::<Vec<_>>()).unwrap();
            h.run();
        };
        filter(&mut h, &["filter", "pack", "market-things"]);
        assert!(shown(&h, "Chest  (chest)") && !shown(&h, "Barrel  (barrel)"));
        filter(&mut h, &["filter", "pack", "own"]);
        assert!(!shown(&h, "Chest  (chest)") && shown(&h, "Barrel  (barrel)"));
        filter(&mut h, &["filter", "pack", "-"]);
        filter(&mut h, &["filter", "tag", "market"]);
        assert!(shown(&h, "Chest  (chest)") && !shown(&h, "Barrel  (barrel)"));
        filter(&mut h, &["filter", "tag", "-"]);
        filter(&mut h, &["filter", "licence", "CC", "BY", "4.0"]);
        assert!(shown(&h, "Chest  (chest)") && !shown(&h, "Barrel  (barrel)"));
        assert!(h.state().page.status(&h.state().ws).contains("filters=licence:CC_BY_4.0"), "{}", h.state().page.status(&h.state().ws));
        // The filters' own controls: *Any* shows everything again.
        h.get_by_label("Any").click();
        h.run();
        assert!(shown(&h, "Chest  (chest)") && shown(&h, "Barrel  (barrel)"));
        // The chest looked at closely: its pack, licence and credit line, its tag (the pack's).
        h.get_by_label("Picture of Chest  (chest)").click();
        h.run();
        assert!(h.query_all_by_label_contains("From the pack Market things").next().is_some());
        h.get_by_label("By Anna");
        h.get_by_label("Licence: CC BY 4.0");
        h.get_by_label("Credit line: Chests by Anna");
        h.get_by_label("market");
        assert!(h.query_all_by_label_contains("Comes with what it needs").next().is_some());
        h.get_by_label("In the project: open it").click();
        h.run();
        assert_eq!(h.state().opened, [(RefKind::Prop, "chest".to_string())]);
        // A tag of the creator's own: kept in the library, found by the tag filter, taken off again.
        let tag = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "A tag of your own");
        tag.focus();
        tag.type_text("treasure");
        h.run();
        h.get_by_label("Add the tag").click();
        h.run();
        let meta = std::fs::read_to_string(dir.join("library/editor/meta.ron")).unwrap();
        assert!(meta.contains("prop:chest") && meta.contains("treasure"), "{meta}");
        filter(&mut h, &["filter", "tag", "treasure"]);
        assert!(shown(&h, "Chest  (chest)") && !shown(&h, "Barrel  (barrel)"));
        h.get_by_label("treasure (take off)").click();
        h.run();
        assert!(!std::fs::read_to_string(dir.join("library/editor/meta.ron")).unwrap_or_default().contains("treasure"));
        // The barrel, the creator's own, says so.
        filter(&mut h, &["filter", "tag", "-"]);
        filter(&mut h, &["look", "prop", "barrel"]);
        h.get_by_label("Your own: sent to the library from a project.");
        let _ = std::fs::remove_dir_all(dir);
    }
}
