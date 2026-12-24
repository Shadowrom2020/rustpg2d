//! A script in a tab: the text with its colours and line numbers, suggestions under the cursor
//! (the script API, the project's own functions, and inside a string argument the ids it can
//! name), the signature of the call being written, what is wrong at its line while typing, and
//! the file's functions as an outline. The thinking is `editor_core::scripts`; this is the
//! text field around it.

use std::path::PathBuf;

use eframe::egui::{self, text::LayoutJob, Color32, FontId, Key, Modifiers, Stroke, TextFormat};
use editor_core::scriptfind;
use editor_core::scripts::{self, Completion, Issue, Known, Paint};
use editor_core::Workspace;

/// How long after the last key the text is checked (seconds).
const CHECK_AFTER: f64 = 0.4;
/// How long a line gone to (a script error, a problem, a function) stays marked, in seconds.
const MARK_FOR: f64 = 4.0;

fn color(p: Paint) -> Color32 {
    // (On a light background: the same hues, darker.)
    if !crate::prefs::dark() {
        return match p {
            Paint::Comment => Color32::from_rgb(70, 120, 70),
            Paint::Str => Color32::from_rgb(170, 90, 20),
            Paint::Num => Color32::from_rgb(70, 120, 30),
            Paint::Keyword => Color32::from_rgb(140, 50, 180),
            Paint::Api => Color32::from_rgb(140, 100, 0),
            Paint::Func => Color32::from_rgb(20, 100, 180),
            Paint::Const => Color32::from_rgb(0, 130, 130),
            Paint::Text => Color32::from_rgb(30, 30, 30),
            Paint::Punct => Color32::from_rgb(90, 90, 90),
        };
    }
    match p {
        Paint::Comment => Color32::from_rgb(110, 150, 110),
        Paint::Str => Color32::from_rgb(230, 170, 110),
        Paint::Num => Color32::from_rgb(180, 210, 140),
        Paint::Keyword => Color32::from_rgb(200, 140, 230),
        Paint::Api => Color32::from_rgb(240, 210, 110),
        Paint::Func => Color32::from_rgb(120, 190, 250),
        Paint::Const => Color32::from_rgb(110, 220, 220),
        Paint::Text => Color32::from_rgb(215, 215, 215),
        Paint::Punct => Color32::from_rgb(170, 170, 170),
    }
}

/// The script as egui lays it out: its colours, what is wrong underlined in red, what the find
/// bar found on a background (`found`: byte ranges, true for the one gone to).
fn highlight(src: &str, font: FontId, issues: &[Issue], user_fns: &[String], found: &[(usize, usize, bool)]) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (what, s, e) in scripts::paint(src, user_fns) {
        let bad = issues.iter().find(|i| s < i.span.1 && i.span.0 < e);
        let (color, underline) = match bad {
            Some(i) if i.warning => (color(what), Stroke::new(1.5_f32, Color32::from_rgb(230, 190, 60))),
            Some(_) => (if crate::prefs::dark() { Color32::from_rgb(255, 120, 110) } else { Color32::from_rgb(190, 20, 20) }, Stroke::new(1.5_f32, Color32::RED)),
            None => (color(what), Stroke::NONE),
        };
        // (Cut where a hit starts or ends: its part gets the background.)
        let mut cuts: Vec<usize> = found.iter().flat_map(|(a, b, _)| [*a, *b]).filter(|c| s < *c && *c < e).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut from = s;
        for to in cuts.into_iter().chain([e]) {
            let background = match found.iter().find(|(a, b, _)| *a <= from && to <= *b) {
                Some((.., true)) => Color32::from_rgb(150, 100, 20),
                Some(_) => Color32::from_rgb(80, 70, 30),
                None => Color32::TRANSPARENT,
            };
            job.append(&src[from..to], 0.0, TextFormat { font_id: font.clone(), color, underline, background, ..Default::default() });
            from = to;
        }
    }
    job
}

/// The find bar (Ctrl+F): what is looked for, the hit gone to, and the hits in all scripts.
#[derive(Default)]
struct Find {
    query: String,
    case: bool,
    /// The hit gone to (an index into this text's hits).
    at: usize,
    /// The field wants the keyboard with the next frame.
    focus: bool,
    /// *In all scripts*: what was looked for and where it was found.
    all: Option<(String, Vec<scriptfind::ScriptHit>)>,
}

/// What a script tab asks of the window.
pub enum Ask {
    /// Go to the definition of this function (in whichever script it is).
    Function(String),
    /// Show this script at this char, with the find bar looking for this text (a hit of
    /// *In all scripts* in another file).
    Found(PathBuf, usize, String),
    /// *Run in the game*: this line (`greet("Ann", 3)`) in the Play tab's game's console.
    Run(String),
}

/// *Run in the game* of a function with parameters: the window asking for their values.
#[derive(Clone, Debug, PartialEq)]
pub struct RunAsk {
    pub function: String,
    pub params: Vec<String>,
    /// What is typed for each, as Rhai (`3`, `"Ann"`, `true`).
    pub values: Vec<String>,
}

impl RunAsk {
    /// The line the console runs.
    pub fn line(&self) -> String {
        format!("{}({})", self.function, self.values.iter().map(|v| if v.trim().is_empty() { "()" } else { v.trim() }).collect::<Vec<_>>().join(", "))
    }
}

pub struct ScriptTab {
    pub path: PathBuf,
    pub text: String,
    saved: String,
    comp: Option<Completion>,
    /// Char index to put the cursor at with the next frame, and one to scroll to.
    set_cursor: Option<usize>,
    /// Chars to select with the next frame (a hit of the find bar), the keyboard left where it is.
    select: Option<(usize, usize)>,
    /// Where the cursor was last (a char index): the find bar starts looking there.
    cursor: usize,
    scroll_to: Option<usize>,
    /// The cursor is to be kept in view with the next frame (the problems under the text came or
    /// went, and the text's place changed size).
    keep_cursor: bool,
    /// Where the text is scrolled to with the next frame (worked out from where a place to show is).
    offset: Option<egui::Vec2>,
    /// Problems were shown under the text last frame.
    issues_shown: bool,
    /// What is wrong in the text as it was when it was checked last.
    issues: Vec<Issue>,
    checked: Option<String>,
    /// When the text last changed (`None`: nothing waits to be checked).
    changed_at: Option<f64>,
    /// The functions of the project's scripts, this one as it is being written.
    signatures: Vec<(String, Vec<String>)>,
    functions: Vec<String>,
    /// When the file was last looked at, and what it holds now when that isn't what was read
    /// or written here (changed by a rename, an agent, another program).
    looked: f64,
    on_disk: Option<String>,
    /// The find bar, while it is open.
    find: Option<Find>,
    /// *Run in the game* asking for the values of a function's parameters.
    pub run_ask: Option<RunAsk>,
    /// The line gone to last (from 0), marked until the time given (`None`: none).
    marked: Option<(usize, Option<f64>)>,
}

impl ScriptTab {
    pub fn open(path: PathBuf) -> ScriptTab {
        let text = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        ScriptTab { path, saved: text.clone(), text, comp: None, set_cursor: None, select: None, cursor: 0, scroll_to: None, keep_cursor: false, offset: None, issues_shown: false, issues: Vec::new(), checked: None, changed_at: Some(0.0), signatures: Vec::new(), functions: Vec::new(), looked: 0.0, on_disk: None, find: None, run_ask: None, marked: None }
    }

    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().to_string()
    }

    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }

    /// Writes the file. The project's functions and ids are read again by the caller. Refused
    /// while the file holds what something else wrote since it was read here (the editor's
    /// *+ New function* of a hook, an agent, another program): its tab asks first.
    pub fn save(&mut self, ws: &mut Workspace) -> Result<(), String> {
        if let Ok(disk) = std::fs::read_to_string(&self.path).map(|t| t.replace("\r\n", "\n")) {
            if disk != self.saved && disk != self.text {
                self.on_disk = Some(disk);
            }
        }
        if self.on_disk.is_some() {
            return Err(format!("{} changed on disk since it was read: its tab asks whether to take the file's or keep yours", self.name()));
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        editor_core::files::write_file(&self.path, &self.text).map_err(|e| format!("{}: {e}", self.name()))?;
        self.saved = self.text.clone();
        self.on_disk = None;
        // (The editor's own write: no change on disk for the watcher of files to report.)
        ws.watch_note(&self.path);
        if ws.db.script_file.as_ref() == Some(&self.path) {
            ws.db.script_text = self.text.clone();
            ws.db.script_saved = self.text.clone();
        }
        Ok(())
    }

    /// Shows char `at` of the text (a problem's place, a function's definition, a script error's
    /// line): the caret there (past the line's indent when `at` starts a line), scrolled into
    /// view, the line marked for a few seconds.
    pub fn reveal(&mut self, at: usize) {
        let start = self.text.chars().take(at).collect::<String>();
        let line = start.matches('\n').count();
        let at = if start.is_empty() || start.ends_with('\n') { at + self.text.chars().skip(at).take_while(|c| *c == ' ' || *c == '\t').count() } else { at };
        self.set_cursor = Some(at);
        self.scroll_to = Some(at);
        self.marked = Some((line, None));
    }

    /// The line gone to last (from 1), while it is marked.
    pub fn marked_line(&self) -> Option<usize> {
        self.marked.map(|(l, _)| l + 1)
    }

    /// Where function `name` is defined in this text (a char index).
    pub fn function_at(&self, name: &str) -> Option<usize> {
        rustpg_engine::script_refs::functions(&self.text).into_iter().find(|f| f.name == name).and_then(|_| self.text.find(&format!("fn {name}"))).map(|b| self.text[..b].chars().count())
    }

    /// `script=main.rhai:saved|changed:problems N:functions N[:suggestions a,b,c]` for the script's `status`.
    pub fn status(&self) -> String {
        let mut s = format!("{}:{}:problems{}:functions{}", self.name(), if self.dirty() { "changed" } else { "saved" }, self.issues.len(), rustpg_engine::script_refs::functions(&self.text).len());
        if let Some(c) = &self.comp {
            s += &format!(":suggestions {}", c.cands.iter().take(5).map(|c| c.insert.as_str()).collect::<Vec<_>>().join(","));
        }
        if let Some(line) = self.marked_line() {
            s += &format!(":line={line}");
        }
        if let Some(f) = &self.find {
            let n = self.hits().len();
            s += &format!(":find={}:{}/{n}", f.query, if n == 0 { 0 } else { f.at.min(n - 1) + 1 });
            if let Some((q, all)) = &f.all {
                s += &format!(":all={q}:{}", all.len());
            }
        }
        s
    }

    /// Where the find bar's text is in this script (char ranges).
    fn hits(&self) -> Vec<(usize, usize)> {
        self.find.as_ref().map(|f| scriptfind::find_in(&self.text, &f.query, f.case)).unwrap_or_default()
    }

    /// The find bar open, looking for `query` (the field gets the keyboard), at the first hit
    /// from the cursor on.
    pub fn find_open(&mut self, query: Option<&str>) {
        let f = self.find.get_or_insert_with(Find::default);
        if let Some(q) = query {
            f.query = q.to_string();
        }
        f.focus = true;
        self.go_hit(0);
    }

    /// Goes to the next hit (`step` 1), the previous one (-1), or the first at or after the
    /// cursor (0): the text is scrolled to it and it is selected.
    fn go_hit(&mut self, step: i32) {
        let hits = self.hits();
        let cursor = self.cursor;
        let Some(f) = self.find.as_mut() else { return };
        if hits.is_empty() {
            f.at = 0;
            return;
        }
        let n = hits.len();
        f.at = match step {
            0 => hits.iter().position(|(a, _)| *a >= cursor).unwrap_or(0),
            1 => (f.at.min(n - 1) + 1) % n,
            _ => (f.at.min(n - 1) + n - 1) % n,
        };
        let (a, b) = hits[f.at];
        self.select = Some((a, b));
        self.scroll_to = Some(a);
    }

    /// The find bar at char `at`, looking for `query` (a hit of another tab's *In all scripts*).
    pub fn find_at(&mut self, query: &str, at: usize) {
        self.cursor = at;
        self.find_open(Some(query));
    }

    /// The script's words for the find bar: `find open TEXT…`, `find next`, `find prev`,
    /// `find case on|off`, `find all` (in all scripts), `find hit K` (the K-th of those, from
    /// 1), `find close`. A hit in another file is asked of the window.
    pub fn find_word(&mut self, ws: &Workspace, args: &[String]) -> Result<Option<Ask>, String> {
        match args.first().map(String::as_str) {
            Some("open") => self.find_open(Some(&args[1..].join(" "))),
            Some("next") => self.go_hit(1),
            Some("prev") => self.go_hit(-1),
            Some("case") => {
                self.find.get_or_insert_with(Find::default).case = args.get(1).map(String::as_str) == Some("on");
                self.go_hit(0);
            }
            Some("all") => self.find_all(ws),
            Some("hit") => {
                let k = args.get(1).and_then(|k| k.parse::<usize>().ok()).filter(|k| *k > 0).ok_or("find hit K (from 1)")?;
                let hit = self.find.as_ref().and_then(|f| f.all.as_ref()).and_then(|(_, all)| all.get(k - 1)).cloned().ok_or(format!("there is no hit {k}: find all first"))?;
                return Ok(self.go_found(&hit));
            }
            Some("close") => self.find = None,
            None => {}
            Some(other) => return Err(format!("find {other}: open TEXT, next, prev, case on|off, all, hit K, close")),
        }
        Ok(None)
    }

    /// *In all scripts*: the find bar's text in every script of the project (this one as it is written).
    fn find_all(&mut self, ws: &Workspace) {
        let Some(f) = self.find.as_mut() else { return };
        let hits = ws.find_in_scripts(&f.query, f.case, Some((&self.path, &self.text)));
        f.all = Some((f.query.clone(), hits));
    }

    /// A hit of *In all scripts*: gone to here, or asked of the window.
    fn go_found(&mut self, hit: &scriptfind::ScriptHit) -> Option<Ask> {
        let query = self.find.as_ref().map(|f| f.query.clone()).unwrap_or_default();
        if hit.path == self.path {
            self.cursor = hit.at;
            self.go_hit(0);
            None
        } else {
            Some(Ask::Found(hit.path.clone(), hit.at, query))
        }
    }

    /// The file looked at now, whether the tab is in view or not (the editor wrote it): taken
    /// when nothing was changed here, else its tab asks.
    pub fn reconcile(&mut self, now: f64) {
        self.looked = f64::NEG_INFINITY;
        self.look_at_file(now);
    }

    /// The file changed on disk under changes typed here: the tab asks (`Some`: the file's text).
    pub fn changed_on_disk(&self) -> bool {
        self.on_disk.is_some()
    }

    /// The tab's question answered: `take` = the file's text (what was typed is lost), else
    /// what is typed stays and a save writes it over the file.
    pub fn answer_disk(&mut self, take: bool, now: f64) {
        let Some(disk) = self.on_disk.take() else { return };
        if take {
            self.text = disk.clone();
            self.changed_at = Some(now);
        }
        self.saved = disk;
    }

    /// The file changed under the tab: taken when nothing was changed here, else asked about.
    fn look_at_file(&mut self, now: f64) {
        if now - self.looked < 1.0 {
            return;
        }
        self.looked = now;
        let Ok(disk) = std::fs::read_to_string(&self.path).map(|t| t.replace("\r\n", "\n")) else { return };
        if disk == self.saved {
            self.on_disk = None;
        } else if !self.dirty() {
            self.text = disk.clone();
            self.saved = disk;
            self.changed_at = Some(now - CHECK_AFTER);
            self.on_disk = None;
        } else {
            self.on_disk = Some(disk);
        }
    }

    /// Checks the text when it has been left alone for a moment.
    fn check(&mut self, ws: &Workspace, now: f64) {
        if self.changed_at.is_none_or(|t| now - t < CHECK_AFTER) && self.checked.is_some() {
            return;
        }
        if self.checked.as_deref() == Some(self.text.as_str()) {
            self.changed_at = None;
            return;
        }
        self.signatures = ws.script_signatures(Some((&self.path, &self.text)));
        self.functions = self.signatures.iter().map(|(n, _)| n.clone()).collect();
        self.issues = ws.script_issues(&self.text, &self.functions);
        self.checked = Some(self.text.clone());
        self.changed_at = None;
    }

    /// The find bar and the hits of *In all scripts* under it (while it is open). Returns what a
    /// hit in another file asks of the window.
    fn find_bar(&mut self, ui: &mut egui::Ui, ws: &Workspace, find_id: egui::Id) -> Option<Ask> {
        let n = self.hits().len();
        let f = self.find.as_mut()?;
        let (mut step, mut close, mut all, mut went) = (None, false, false, None);
        ui.horizontal_wrapped(|ui| {
            let by = ui.label("Find").id;
            let r = ui.add(egui::TextEdit::singleline(&mut f.query).id(find_id).hint_text("text in the script").desired_width(240.0)).labelled_by(by);
            if std::mem::take(&mut f.focus) {
                r.request_focus();
            }
            if r.changed() {
                step = Some(0);
            }
            // (A field of one line gives up the keyboard on Enter and Escape: what they were for is done here.)
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                step = Some(if ui.input(|i| i.modifiers.shift) { -1 } else { 1 });
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                close = true;
            }
            if ui.add_enabled(n > 0, egui::Button::new("Previous")).on_hover_text("The hit before (Shift+Enter, Shift+F3)").clicked() {
                step = Some(-1);
            }
            if ui.add_enabled(n > 0, egui::Button::new("Next")).on_hover_text("The next hit (Enter, F3)").clicked() {
                step = Some(1);
            }
            if ui.checkbox(&mut f.case, "Same case").on_hover_text("Upper and lower case must be as typed").changed() {
                step = Some(0);
            }
            match n {
                _ if f.query.is_empty() => ui.weak(""),
                0 => ui.colored_label(ui.visuals().warn_fg_color, "not found"),
                n => ui.weak(format!("{} of {n}", f.at.min(n - 1) + 1)),
            };
            if ui.add_enabled(!f.query.is_empty(), egui::Button::new("In all scripts")).on_hover_text("Lists where it is in every script of the project; a click goes to the line").clicked() {
                all = true;
            }
            if ui.button("Close").on_hover_text("Escape").clicked() {
                close = true;
            }
        });
        if let Some((q, hits)) = &f.all {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(match hits.len() {
                        0 => format!("\"{q}\" is in no script"),
                        1 => format!("\"{q}\": 1 place in the scripts"),
                        n => format!("\"{q}\": {n} places in the scripts"),
                    });
                    if ui.small_button("Close the list").clicked() {
                        went = Some(None);
                    }
                });
                egui::ScrollArea::vertical().id_salt("found in all").max_height(150.0).show(ui, |ui| {
                    for (k, h) in hits.iter().enumerate() {
                        let mut job = LayoutJob::default();
                        job.append(&format!("{}:{}  ", h.file, h.line), 0.0, TextFormat { font_id: FontId::proportional(13.0), color: ui.visuals().weak_text_color(), ..Default::default() });
                        job.append(&h.text, 0.0, TextFormat { font_id: egui::TextStyle::Monospace.resolve(ui.style()), color: ui.visuals().text_color(), ..Default::default() });
                        let r = ui.add(egui::Label::new(job).truncate().sense(egui::Sense::click()));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}:{}", h.file, h.line)));
                        if r.on_hover_text("Go to this line").clicked() {
                            went = Some(Some(k));
                        }
                    }
                });
            });
        }
        if ui.input(|i| i.key_pressed(Key::F3)) && n > 0 {
            step = Some(if ui.input(|i| i.modifiers.shift) { -1 } else { 1 });
        }
        if close {
            self.find = None;
            return None;
        }
        if all {
            self.find_all(ws);
        }
        if let Some(s) = step {
            self.go_hit(s);
        }
        match went {
            Some(None) => {
                if let Some(f) = self.find.as_mut() {
                    f.all = None;
                }
                None
            }
            Some(Some(k)) => {
                let hit = self.find.as_ref().and_then(|f| f.all.as_ref()).and_then(|(_, a)| a.get(k)).cloned()?;
                self.go_found(&hit)
            }
            None => None,
        }
    }

    /// The tab. Returns what it asks of the window.
    /// *Run in the game* of `asked`: the script saved first (the running game reads it again),
    /// then the call asked of the window.
    fn run_now(&mut self, ws: &mut Workspace, asked: &RunAsk) -> Option<Ask> {
        if self.dirty() {
            if let Err(e) = self.save(ws) {
                ws.set_status(format!("Not run: the script couldn't be saved ({e})"));
                return None;
            }
        }
        ws.set_status(format!("Running {} in the game", asked.line()));
        Some(Ask::Run(asked.line()))
    }

    /// The window asking for a function's parameters. Returns them once *Run* is clicked.
    fn run_window(&mut self, ctx: &egui::Context) -> Option<RunAsk> {
        let a = self.run_ask.as_mut()?;
        let (mut go, mut open, mut cancel) = (false, true, false);
        egui::Window::new(format!("Run {}() in the game", a.function)).id(egui::Id::unique(("run in the game", &self.path))).collapsible(false).resizable(false).min_width(380.0).pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).open(&mut open).show(ctx, |ui| {
            ui.weak("Each value as a script writes it: 3, \"Ann\", true");
            egui::Grid::new("run params").num_columns(2).show(ui, |ui| {
                for (p, v) in a.params.iter().zip(a.values.iter_mut()) {
                    let l = ui.label(p.as_str());
                    let r = ui.add(egui::TextEdit::singleline(v).desired_width(180.0).font(egui::TextStyle::Monospace)).labelled_by(l.id);
                    go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.end_row();
                }
            });
            ui.monospace(a.line());
            ui.horizontal(|ui| {
                go |= ui.button("Run").clicked();
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if !open || cancel {
            self.run_ask = None;
        }
        if go {
            return self.run_ask.take();
        }
        None
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) -> Option<Ask> {
        let now = ui.input(|i| i.time);
        self.look_at_file(now);
        self.check(ws, now);
        if self.changed_at.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
        let mut ask = None;
        let id = egui::Id::unique(("script text", &self.path));
        let font = egui::TextStyle::Monospace.resolve(ui.style());

        // The bar: the file, what is wrong, saving.
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(self.name()).strong());
            if self.dirty() {
                if ui.button("Save").on_hover_text("Ctrl+S saves everything").clicked() {
                    match self.save(ws) {
                        Ok(()) => {
                            ws.refresh_refs();
                            ws.set_status(format!("Saved {}", self.name()));
                        }
                        Err(e) => ws.set_status(e),
                    }
                }
                ui.weak("changed");
            }
            let (errors, warnings) = (self.issues.iter().filter(|i| !i.warning).count(), self.issues.iter().filter(|i| i.warning).count());
            match (errors, warnings) {
                (0, 0) if self.changed_at.is_some() => ui.weak("checking…"),
                (0, 0) => ui.weak("no problems"),
                (e, w) => ui.colored_label(if e > 0 { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, format!("{e} wrong, {w} to look at")),
            };
            if self.on_disk.is_some() {
                ui.separator();
                ui.colored_label(ui.visuals().warn_fg_color, "The file changed outside this tab.");
                if ui.button("Take the file's").on_hover_text("What was typed here since it was saved is lost").clicked() {
                    self.answer_disk(true, now);
                } else if ui.button("Keep mine").on_hover_text("Saving writes this text over the file's").clicked() {
                    self.answer_disk(false, now);
                }
            }
        });

        // The find bar: Ctrl+F opens it (with the text chosen in the script), Enter / F3 go to the
        // next hit, Shift with them to the one before, Escape closes it.
        let focused = ui.memory(|m| m.has_focus(id));
        let find_id = egui::Id::unique(("script find", &self.path));
        let in_find = ui.memory(|m| m.has_focus(find_id));
        if (focused || in_find || ui.ui_contains_pointer()) && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            let chosen = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range()).filter(|r| !r.is_empty()).map(|r| {
                let (a, b) = (usize::from(r.primary.index.min(r.secondary.index)), usize::from(r.primary.index.max(r.secondary.index)));
                self.text.chars().skip(a).take(b - a).collect::<String>()
            });
            self.find_open(chosen.as_deref().filter(|t| !t.contains('\n')));
        }
        if let Some(ask_here) = self.find_bar(ui, ws, find_id) {
            ask = Some(ask_here);
        }

        // Keys for the open suggestions (taken before the text field sees them).
        let mut accept_now = None;
        if let Some(comp) = &mut self.comp {
            if focused {
                ui.input_mut(|i| {
                    let n = comp.cands.len().max(1);
                    if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                        comp.sel = (comp.sel + 1) % n;
                    }
                    if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                        comp.sel = (comp.sel + n - 1) % n;
                    }
                    if i.consume_key(Modifiers::NONE, Key::Tab) || i.consume_key(Modifiers::NONE, Key::Enter) {
                        accept_now = Some(comp.sel);
                    }
                });
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.comp = None;
            }
        } else if self.find.is_some() && focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.find = None;
        }
        let force = focused && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space));
        let mut changed = false;
        if let Some(comp) = accept_now.and_then(|_| self.comp.take()) {
            if let Some(at) = accept_now.and_then(|k| scripts::accept_at(&mut self.text, &comp, k)) {
                self.set_cursor = Some(at);
                changed = true;
            }
        }
        // Undo and redo of the text. The field's own way back also holds places of the cursor (a
        // click, what the find bar chose), and stepping through those looks as if Ctrl+Z did
        // nothing: a step here goes on until the text is another one.
        if focused {
            let redo = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y));
            if redo || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                changed |= step_text(ui.ctx(), id, &mut self.text, redo);
            }
        }
        if let Some((a, b)) = self.select.take() {
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
            state.store(ui.ctx(), id);
        }
        if let Some(ci) = self.set_cursor.take() {
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(ci))));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
        }

        // The call around the cursor (as it was a frame ago): its parameters, the one being written.
        let cursor_before = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range()).map(|r| usize::from(r.primary.index));
        let call = cursor_before.and_then(|ci| scripts::analyze(&self.text[..scripts::byte_of(&self.text, ci)]).1);
        ui.horizontal(|ui| {
            ui.set_min_height(18.0);
            match call.as_ref().and_then(|c| scripts::signature_of(c, &self.signatures).map(|s| (c, s))) {
                Some((c, (params, doc))) => {
                    let mut job = LayoutJob::default();
                    let normal = TextFormat { font_id: font.clone(), color: ui.visuals().text_color(), ..Default::default() };
                    let strong = TextFormat { font_id: font.clone(), color: ui.visuals().strong_text_color(), underline: Stroke::new(1.0_f32, ui.visuals().warn_fg_color), ..Default::default() };
                    job.append(&format!("{}(", c.name), 0.0, normal.clone());
                    for (k, p) in params.iter().enumerate() {
                        if k > 0 {
                            job.append(", ", 0.0, normal.clone());
                        }
                        job.append(p, 0.0, if k == c.arg { strong.clone() } else { normal.clone() });
                    }
                    job.append(")", 0.0, normal);
                    job.append(&format!("   {doc}"), 0.0, TextFormat { font_id: FontId::proportional(12.0), color: ui.visuals().weak_text_color(), ..Default::default() });
                    ui.label(job);
                }
                None => {
                    ui.weak("Ctrl+Space: suggestions · Tab or Enter takes one · Ctrl+click a function: go to it");
                }
            }
        });
        ui.separator();

        // The outline: the file's functions.
        let outline: Vec<(String, usize)> = rustpg_engine::script_refs::functions(&self.text).into_iter().filter_map(|f| self.text.find(&format!("fn {}", f.name)).map(|b| (f.name, self.text[..b].chars().count()))).collect();
        let mut run: Option<String> = None;
        egui::Panel::left(egui::Id::unique(("script outline", &self.path))).default_size(170.0).resizable(true).show(ui, |ui| {
            ui.weak(editor_core::words::count_of(outline.len(), "function"));
            egui::ScrollArea::vertical().id_salt("outline").auto_shrink([false, false]).show(ui, |ui| {
                for (name, at) in &outline {
                    let r = ui.add(egui::Button::selectable(false, format!("{name}()")).truncate()).on_hover_text("Click: go there. Right-click: run it in the game");
                    if r.clicked() {
                        self.reveal(*at);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Run in the game…").on_hover_text("Saves the script and calls the function in the Play tab's game (started when none runs); what comes back shows in its Console").clicked() {
                            run = Some(name.clone());
                            ui.close();
                        }
                    });
                }
            });
        });
        // *Run in the game*: at once without parameters, else their values are asked for.
        if let Some(name) = run {
            let params = editor_core::scripts::defined_signatures(&self.text).into_iter().find(|(f, _)| *f == name).map(|(_, p)| p).unwrap_or_default();
            let asked = RunAsk { function: name, values: vec![String::new(); params.len()], params };
            if asked.params.is_empty() {
                ask = self.run_now(ws, &asked);
            } else {
                self.run_ask = Some(asked);
            }
        }
        if let Some(a) = self.run_window(ui.ctx()) {
            ask = self.run_now(ws, &a);
        }
        // What is wrong, under the text: a click goes to the line.
        if !self.issues.is_empty() {
            egui::Panel::bottom(egui::Id::unique(("script issues", &self.path))).default_size(86.0).resizable(true).show(ui, |ui| {
                let mut go = None;
                egui::ScrollArea::vertical().id_salt("issues").auto_shrink([false, false]).show(ui, |ui| {
                    for i in &self.issues {
                        let color = if i.warning { ui.visuals().warn_fg_color } else { ui.visuals().error_fg_color };
                        if ui.add(egui::Label::new(egui::RichText::new(format!("Line {}: {}", i.line, i.message)).color(color)).truncate().sense(egui::Sense::click())).on_hover_text(i.message.as_str()).clicked() {
                            go = Some(self.text[..i.span.0.min(self.text.len())].chars().count());
                        }
                    }
                });
                if let Some(at) = go {
                    self.reveal(at);
                }
            });
        }

        // The text.
        let typed: Vec<String> = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect());
        let enter = ui.input(|i| i.key_pressed(Key::Enter)) && accept_now.is_none();
        let (issues, user_fns) = (self.issues.clone(), self.functions.clone());
        // (What the find bar found, in bytes; worked out again for the text being laid out.)
        let find = self.find.as_ref().map(|f| (f.query.clone(), f.case, f.at));
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
            let src = buf.as_str();
            let found: Vec<(usize, usize, bool)> = find.as_ref().map(|(q, case, at)| scriptfind::find_in(src, q, *case).into_iter().enumerate().map(|(k, (a, b))| (scripts::byte_of(src, a), scripts::byte_of(src, b), k == *at)).collect()).unwrap_or_default();
            let mut job = highlight(src, font.clone(), &issues, &user_fns, &found);
            job.wrap.max_width = f32::INFINITY;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let rows = self.text.lines().count().max(1) + usize::from(self.text.ends_with('\n'));
        // (The problems under the text came or went: the cursor being typed at stays where it
        // can be seen.)
        if self.issues_shown != !self.issues.is_empty() {
            self.issues_shown = !self.issues.is_empty();
            self.keep_cursor = ui.memory(|m| m.has_focus(id));
        }
        // A place gone to (a hit, a problem, a function): a third down from the top; the cursor
        // kept in view: as little as needed.
        let scroll_to = self.scroll_to.take().map(|ci| (ci, true)).or_else(|| std::mem::take(&mut self.keep_cursor).then_some((self.cursor, false)));
        // (Marked from the frame it is first shown, for a few seconds; typing ends it.)
        if let Some((_, until)) = &mut self.marked {
            let until = *until.get_or_insert(now + MARK_FOR);
            if now > until {
                self.marked = None;
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((until - now).max(0.05)));
            }
        }
        let marked = self.marked.map(|(l, _)| l);
        let text = &mut self.text;
        let mut area = egui::ScrollArea::both().id_salt("script text").auto_shrink([false, false]);
        if let Some(o) = self.offset.take() {
            area = area.scroll_offset(o);
        }
        let scrolled = area.show(ui, |ui| {
            // (Where the content starts: places in it are measured from here.)
            let origin = ui.max_rect().min.to_vec2();
            ui.horizontal_top(|ui| {
                let numbers: String = (1..=rows).map(|n| format!("{n:>4}\n")).collect();
                ui.add(egui::Label::new(egui::RichText::new(numbers).font(font.clone()).color(ui.visuals().weak_text_color())).selectable(false));
                let out = egui::TextEdit::multiline(text).id(id).code_editor().desired_width(f32::INFINITY).desired_rows(30).lock_focus(true).layouter(&mut layouter).show(ui);
                out.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MultilineTextInput, true, "The script"));
                let place = scroll_to.map(|(ci, jump)| (out.galley.pos_from_cursor(egui::text::CCursor::new(ci)).translate(out.galley_pos.to_vec2() - origin), jump));
                // The line gone to, marked across the text and in the margin of numbers.
                if let Some(line) = marked {
                    let start: usize = text.split_inclusive('\n').take(line).map(|l| l.chars().count()).sum();
                    let row = out.galley.pos_from_cursor(egui::text::CCursor::new(start)).translate(out.galley_pos.to_vec2());
                    let band = egui::Rect::from_x_y_ranges(out.response.rect.x_range(), row.y_range()).expand2(egui::vec2(0.0, 1.0));
                    let color = ui.visuals().warn_fg_color;
                    ui.painter().rect_filled(band, 2.0, color.gamma_multiply(0.18));
                    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(band.left() - 6.0, band.top()), egui::vec2(3.0, band.height())), 1.0, color);
                }
                (out, place)
            })
            .inner
        });
        let (out, place) = scrolled.inner;
        if let Some((r, jump)) = place {
            if let Some(o) = reveal_offset(r, jump, scrolled.inner_rect.size(), scrolled.state.clamped_offset()) {
                self.offset = Some(o);
                ui.ctx().request_repaint();
            }
        }
        // A click into the empty space below the last line is one into the text, at its end (the
        // text is short, or the view grew as the find bar closed and still glides down to it).
        if out.response.clicked_elsewhere() && ui.rect_contains_pointer(scrolled.inner_rect) && ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| p.y > out.response.rect.bottom())) {
            self.set_cursor = Some(self.text.chars().count());
            ui.ctx().request_repaint();
        }
        changed |= out.response.changed();
        if out.response.changed() {
            self.marked = None;
        }
        let cursor = out.cursor_range.map(|r| usize::from(r.primary.index));
        if let Some(ci) = cursor.filter(|_| out.response.has_focus()) {
            self.cursor = ci;
        }

        // What typing adds by itself: the indent of a new line, the closer of a bracket.
        if out.response.changed() {
            if let Some(ci) = cursor {
                let typed_one = typed.last().filter(|t| t.chars().count() == 1).and_then(|t| t.chars().next());
                if let Some(at) = scripts::after_typing(&mut self.text, ci, typed_one, enter) {
                    self.set_cursor = Some(at);
                }
            }
        }
        if changed {
            self.changed_at = Some(now);
        }

        // Suggestions: after typing (or Ctrl+Space), from the text before the cursor.
        match cursor {
            Some(ci) => {
                let typed_now = changed && !typed.is_empty();
                let force = force || self.comp.as_ref().is_some_and(|c| c.forced);
                if typed_now || force || self.comp.is_some() {
                    let known = Known { db: &ws.project.db, maps: &ws.refs.maps, spawns: &ws.refs.spawns, targets: &ws.refs.targets, flags: &ws.refs.all_flags, vars: &ws.refs.vars, functions: &self.functions, signatures: &self.signatures, factions: &ws.refs.factions };
                    self.comp = scripts::complete(&self.text, ci, &known, typed_now, force, self.comp.as_ref());
                }
            }
            None => self.comp = None,
        }
        // While the suggestions are open, Esc closes them and the text keeps the keyboard.
        ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: self.comp.is_some() }));

        // Ctrl+click: the definition of the function under the cursor.
        if out.response.clicked() && ui.input(|i| i.modifiers.command) {
            if let Some(ci) = cursor {
                let word = scripts::word_at(&self.text, ci).to_string();
                if self.functions.contains(&word) {
                    match self.function_at(&word) {
                        Some(at) => self.reveal(at),
                        None => ask = Some(Ask::Function(word)),
                    }
                }
            }
        }

        // The suggestions under the cursor.
        if let (Some(comp), Some(ci)) = (&self.comp, cursor) {
            let r = out.galley.pos_from_cursor(egui::text::CCursor::new(ci)).translate(out.galley_pos.to_vec2());
            let mut clicked = None;
            egui::Area::new(egui::Id::unique("script suggestions")).order(egui::Order::Foreground).fixed_pos(r.left_bottom() + egui::vec2(0.0, 2.0)).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(520.0);
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for (k, cand) in comp.cands.iter().enumerate() {
                            let mut job = LayoutJob::default();
                            job.append(&cand.label, 0.0, TextFormat { font_id: font.clone(), color: if k == comp.sel { ui.visuals().strong_text_color() } else { ui.visuals().text_color() }, ..Default::default() });
                            if !cand.detail.is_empty() {
                                job.append(&format!("   {}", cand.detail), 0.0, TextFormat { font_id: FontId::proportional(12.0), color: ui.visuals().weak_text_color(), ..Default::default() });
                            }
                            let resp = ui.selectable_label(k == comp.sel, job);
                            if k == comp.sel {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                clicked = Some(k);
                            }
                        }
                    });
                });
            });
            if let Some(k) = clicked {
                let comp = self.comp.take().expect("checked above");
                if let Some(at) = scripts::accept_at(&mut self.text, &comp, k) {
                    self.set_cursor = Some(at);
                    self.changed_at = Some(now);
                }
            }
        }
        // What agents and the watcher of files see as the script being written.
        if ws.db.script_file.as_ref() != Some(&self.path) || ws.db.script_dirty != self.dirty() {
            ws.db.script_file = Some(self.path.clone());
            ws.db.script_dirty = self.dirty();
        }
        ask
    }
}

/// Where the text is scrolled to show `r` (a place in it, measured from the content's top left)
/// in a view of `view` scrolled to `now`: `jump` (a place gone to) a third down from the top,
/// else as little as needed. Sideways only as far as needed: the line numbers stay in view
/// whenever the place fits beside them. `None`: it is in view as it is.
fn reveal_offset(r: egui::Rect, jump: bool, view: egui::Vec2, now: egui::Vec2) -> Option<egui::Vec2> {
    let row = r.height().max(1.0);
    // (Room under the place: a floating scroll bar lies over the last line in view.)
    let below = row * 1.5;
    let y = if jump {
        r.top() - view.y / 3.0
    } else if r.top() < now.y {
        r.top() - row
    } else if r.bottom() + below > now.y + view.y {
        r.bottom() + below - view.y
    } else {
        now.y
    };
    let margin = 48.0;
    let x = if r.right() + margin <= view.x {
        0.0
    } else if r.left() >= now.x + margin && r.right() + margin <= now.x + view.x {
        now.x
    } else {
        r.right() + margin - view.x
    };
    let to = egui::vec2(x.max(0.0), y.max(0.0));
    ((to - now).length() > 0.5).then_some(to)
}

/// One step back (or on, `redo`) in what was typed into the text field `id`: over the steps that
/// only moved the cursor, to the nearest one with another text. False, and nothing done, when
/// there is none.
fn step_text(ctx: &egui::Context, id: egui::Id, text: &mut String, redo: bool) -> bool {
    let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) else { return false };
    let mut way = state.undoer();
    let mut at = (state.cursor.char_range().unwrap_or_default(), text.clone());
    loop {
        let Some(next) = (if redo { way.redo(&at) } else { way.undo(&at) }).cloned() else { return false };
        at = next;
        if at.1 != *text {
            break;
        }
    }
    state.cursor.set_char_range(Some(at.0));
    state.set_undoer(way);
    state.store(ctx, id);
    *text = at.1;
    true
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        tab: ScriptTab,
        asked: Vec<String>,
        dir: PathBuf,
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

    /// A script of its own in a scratch copy of the example.
    fn script(test: &str, text: &str) -> Harness<'static, State> {
        let dir = std::env::temp_dir().join(format!("rustpg-script-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let path = dir.join("scripts/test.rhai");
        std::fs::write(&path, text).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.refresh_refs();
        let state = State { ws, tab: ScriptTab::open(path), asked: Vec::new(), dir };
        Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, s: &mut State| match s.tab.show(ui, &mut s.ws) {
                Some(Ask::Function(f)) => s.asked.push(f),
                Some(Ask::Run(line)) => s.asked.push(format!("run {line}")),
                Some(Ask::Found(path, at, query)) => s.asked.push(format!("{}:{at}:{query}", path.file_name().unwrap().to_string_lossy())),
                None => {}
            },
            state,
        )
    }

    #[test]
    fn a_script_shows_its_functions_and_what_is_wrong_and_is_saved() {
        let mut h = script("check", "fn greet() {\n    say(\"Hello\");\n}\n\nfn reward() {\n    give_item(\"no_such_item\", 1);\n    then_call(\"greet\");\n}\n");
        h.run();
        // Its functions are the outline; an id that isn't there is said with its line.
        assert!(h.query_all_by_label("greet()").next().is_some() && h.query_all_by_label("reward()").next().is_some());
        assert_eq!(h.state().tab.issues.len(), 1, "{:?}", h.state().tab.issues);
        assert_eq!(h.state().tab.issues[0].line, 6);
        assert!(h.query_all_by_label_contains("Line 6: ").next().is_some());
        assert!(h.query_all_by_label("Save").next().is_none(), "nothing to save yet");
        // The text put right: checked again a moment later, and saved with its button.
        let fixed = h.state().tab.text.replace("no_such_item", "potion");
        h.state_mut().tab.text = fixed.clone();
        h.state_mut().tab.changed_at = Some(-1.0);
        h.run();
        assert!(h.state().tab.issues.is_empty(), "{:?}", h.state().tab.issues);
        assert!(h.query_all_by_label("no problems").next().is_some());
        h.state_mut().ws.watch_resnapshot();
        h.get_by_label("Save").click();
        h.run();
        let s = h.state();
        assert!(!s.tab.dirty());
        assert_eq!(std::fs::read_to_string(&s.tab.path).unwrap(), fixed);
        assert!(s.ws.refs.functions.contains(&"reward".to_string()), "the project knows the new functions");
        // The editor's own write is no change on disk (the watcher of files looks once a second).
        std::thread::sleep(std::time::Duration::from_millis(1100));
        h.state_mut().ws.watch_project();
        assert!(!h.state().ws.status.0.contains("Changed on disk"), "{}", h.state().ws.status.0);
        assert_eq!(h.state().ws.watch.status(), "clean");
        // Something that doesn't compile is said with the compiler's line.
        h.state_mut().tab.text = "fn broken() {\n    let x = ;\n}\n".into();
        h.state_mut().tab.changed_at = Some(-1.0);
        h.run();
        assert!(h.state().tab.issues.iter().any(|i| i.line == 2 && !i.warning), "{:?}", h.state().tab.issues);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_line_gone_to_has_the_caret_and_is_marked() {
        let text: String = (1..=80).map(|k| if k == 60 { "    let oops = no_such_thing + 1;\n".to_string() } else { format!("// line {k}\n") }).collect();
        let mut h = script("reveal", &text);
        h.run();
        // A script error's place: the start of line 60, as the window gives it.
        let at: usize = text.split_inclusive('\n').take(59).map(|l| l.chars().count()).sum();
        h.state_mut().tab.reveal(at);
        h.run_steps(4);
        let s = h.state();
        assert_eq!(s.tab.marked_line(), Some(60));
        assert!(s.tab.status().ends_with(":line=60"), "{}", s.tab.status());
        // The caret on that line, past its indent, with the keyboard.
        let id = egui::Id::unique(("script text", &s.tab.path));
        let caret = egui::text_edit::TextEditState::load(&h.ctx, id).and_then(|st| st.cursor.char_range()).map(|r| usize::from(r.primary.index));
        assert_eq!(caret, Some(at + 4));
        assert!(h.ctx.memory(|m| m.has_focus(id)));
        // Scrolled to it: the text field's place is moved up so line 60 is in view.
        let field = h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "The script").rect();
        assert!(field.top() < -300.0, "scrolled down to line 60: {field:?}");
        // Typing ends the mark.
        h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "The script").type_text("y");
        h.run_steps(3);
        assert_eq!(h.state().tab.marked_line(), None);
        assert!(h.state().tab.text.contains("    yl"), "typed at the caret");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_function_is_run_in_the_game_with_its_arguments_asked_for() {
        let mut h = script("run", "fn hello() {\n    say(\"Hi\");\n}\n\nfn pay(who, amount) {\n    say(who + \" pays \" + amount);\n}\n");
        h.run();
        // Without parameters: at once.
        h.get_by_label("hello()").click_secondary();
        h.run();
        h.get_by_label("Run in the game…").click();
        h.run();
        assert_eq!(h.state().asked, ["run hello()"]);
        // With parameters: a window asks for their values (as a script writes them), the script
        // changed meanwhile is saved first.
        h.state_mut().tab.text.push_str("\n// changed\n");
        h.get_by_label("pay()").click_secondary();
        h.run();
        h.get_by_label("Run in the game…").click();
        h.run();
        assert!(h.state().tab.run_ask.is_some());
        // (In the middle of the window, not over its menu bar.)
        h.run();
        let middle = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "who").rect().center();
        assert!((middle.x - 500.0).abs() < 200.0 && (middle.y - 350.0).abs() < 120.0, "the window is centred: {middle:?}");
        let who = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "who");
        who.focus();
        who.type_text("\"Ann\"");
        let amount = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "amount");
        amount.focus();
        amount.type_text("3");
        h.run();
        h.get_by_label("Run").click();
        h.run();
        assert_eq!(h.state().asked.last().unwrap(), "run pay(\"Ann\", 3)");
        assert!(!h.state().tab.dirty(), "saved before running");
        assert!(std::fs::read_to_string(&h.state().tab.path).unwrap().ends_with("// changed\n"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ctrl_f_finds_in_the_script_and_in_all_scripts() {
        let mut h = script("find", "fn greet() {\n    say(\"quorble\");\n}\n\nfn other() {\n    say(\"Quorble again\");\n}\n");
        let other = h.state().dir.join("scripts/other.rhai");
        std::fs::write(&other, "fn far() {\n    say(\"quorble from afar\");\n}\n").unwrap();
        h.run();
        // Ctrl+F in the text opens the bar with the keyboard in its field; typing finds as it goes.
        h.get_by_label("The script").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
        h.run_steps(2);
        h.get_by_label("Find").type_text("quorble");
        h.run_steps(2);
        assert!(h.state().tab.status().ends_with(":find=quorble:1/2"), "{}", h.state().tab.status());
        h.get_by_label("1 of 2");
        // Next and back; Same case leaves the one in capitals out.
        h.get_by_label("Next").click();
        h.run();
        assert!(h.state().tab.status().ends_with(":find=quorble:2/2"), "{}", h.state().tab.status());
        h.get_by_label("Previous").click();
        h.run();
        assert!(h.state().tab.status().ends_with(":find=quorble:1/2"));
        h.get_by_label("Same case").click();
        h.run();
        assert!(h.state().tab.status().ends_with(":find=quorble:1/1"), "{}", h.state().tab.status());
        h.get_by_label("Same case").click();
        h.run();
        // In all scripts: this one and the other file, a click on the other's line asks for its tab.
        h.get_by_label("In all scripts").click();
        h.run_steps(2);
        h.get_by_label("\"quorble\": 3 places in the scripts");
        h.get_by_label("test.rhai:6").click();
        h.run();
        assert!(h.state().tab.status().ends_with(":find=quorble:2/2:all=quorble:3"), "a hit here is gone to: {}", h.state().tab.status());
        h.get_by_label("other.rhai:2").click();
        h.run();
        assert_eq!(h.state().asked, ["other.rhai:20:quorble"]);
        // Escape in the field closes the bar.
        h.get_by_label("Find").click();
        h.run();
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(h.query_by_label("Find").is_none() && !h.state().tab.status().contains(":find="));
        // The script's words do the same.
        {
            let s = h.state_mut();
            assert!(s.tab.find_word(&s.ws, &["open".into(), "quorble".into()]).unwrap().is_none());
            s.tab.find_word(&s.ws, &["all".into()]).unwrap();
            assert!(s.tab.status().contains(":find=quorble:") && s.tab.status().ends_with(":all=quorble:3"), "{}", s.tab.status());
            let k = s.tab.find.as_ref().and_then(|f| f.all.as_ref()).map(|(_, all)| all.iter().position(|h| h.path == other).unwrap() + 1).unwrap();
            assert!(matches!(s.tab.find_word(&s.ws, &["hit".into(), k.to_string()]).unwrap(), Some(Ask::Found(p, 20, q)) if p == other && q == "quorble"));
            assert!(s.tab.find_word(&s.ws, &["hit".into(), "9".into()]).is_err());
        }
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_place_gone_to_is_shown_with_the_line_numbers_beside_it() {
        let view = egui::vec2(800.0, 400.0);
        let at = |x: f32, y: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(60.0, 15.0));
        // A hit far down, near the left: a third down from the top, not scrolled sideways.
        assert_eq!(reveal_offset(at(300.0, 3000.0), true, view, egui::vec2(0.0, 0.0)), Some(egui::vec2(0.0, 3000.0 - 400.0 / 3.0)));
        // Scrolled sideways before: back to the line numbers when the hit fits beside them.
        assert_eq!(reveal_offset(at(300.0, 3000.0), true, view, egui::vec2(200.0, 0.0)).unwrap().x, 0.0);
        // A hit beyond the right edge: only as far as needed.
        let o = reveal_offset(at(1200.0, 100.0), true, view, egui::vec2(0.0, 0.0)).unwrap();
        assert!(o.x > 400.0 && o.x < 600.0, "{o:?}");
        // The cursor kept in view: nothing when it shows; just above the scroll bar when it is under it.
        assert_eq!(reveal_offset(at(100.0, 200.0), false, view, egui::vec2(0.0, 0.0)), None);
        let o = reveal_offset(at(100.0, 395.0), false, view, egui::vec2(0.0, 0.0)).unwrap();
        assert!(o.y >= 395.0 + 15.0 - 400.0 + 15.0, "{o:?}");
    }

    #[test]
    fn a_file_changed_outside_is_taken_or_asked_about() {
        let mut h = script("outside", "fn a() {\n}\n");
        h.run();
        // Nothing typed here: the file's new text is taken.
        std::fs::write(&h.state().tab.path, "fn a() {\n}\n\nfn b() {\n}\n").unwrap();
        h.state_mut().tab.looked = -10.0;
        h.run();
        assert!(h.state().tab.text.contains("fn b()") && !h.state().tab.dirty());
        // Typed here and changed there: asked, and what is kept is this text.
        h.state_mut().tab.text.push_str("// mine\n");
        std::fs::write(&h.state().tab.path, "fn c() {\n}\n").unwrap();
        h.state_mut().tab.looked = -10.0;
        h.run();
        assert!(h.query_all_by_label("The file changed outside this tab.").next().is_some());
        h.get_by_label("Keep mine").click();
        h.run();
        assert!(h.state().tab.text.ends_with("// mine\n") && h.state().tab.dirty());
        assert!(h.query_all_by_label("The file changed outside this tab.").next().is_none());
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Ctrl+Z takes typing back also after the cursor was moved about (a click, the find bar):
    /// the text field counts each place of the cursor as a step of its own, and only stepped
    /// through those (E4 of the editor's complete test).
    #[test]
    fn undo_takes_typing_back_over_places_of_the_cursor() {
        let before = "fn a() {\n    say(\"one\");\n}\n\nfn b() {\n    say(\"two\");\n}\n";
        let mut h = script("undo", before);
        h.run();
        h.state_mut().tab.set_cursor = Some(before.chars().count());
        h.run_steps(3);
        h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "The script").type_text("// more");
        // (A step of the field's own is made when nothing moved for a second.)
        h.run_steps(90);
        assert_eq!(h.state().tab.text, format!("{before}// more"));
        // The cursor goes elsewhere three times, each long enough to count.
        for k in [3, 20, 40] {
            h.state_mut().tab.select = Some((k, k + 2));
            h.run_steps(90);
        }
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(3);
        assert_eq!(h.state().tab.text, before, "one Ctrl+Z took the typing back");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
        h.run_steps(3);
        assert_eq!(h.state().tab.text, format!("{before}// more"), "and Ctrl+Y brought it back");
        // The empty space below the last line belongs to the text too: a click there has the keyboard.
        let id = egui::Id::unique(("script text", &h.state().tab.path));
        h.ctx.memory_mut(|m| m.surrender_focus(id));
        h.run_steps(2);
        let field = h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "The script").rect();
        let below = egui::pos2(field.left() + 80.0, field.bottom() + 20.0);
        h.drag_at(below);
        h.run_steps(1);
        h.drop_at(below);
        h.run_steps(4);
        assert!(h.ctx.memory(|m| m.has_focus(id)), "{field:?}");
        assert_eq!(h.state().tab.text, format!("{before}// more"));
        // Nothing left to take back: the text stays.
        for _ in 0..4 {
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
            h.run_steps(3);
        }
        assert_eq!(h.state().tab.text, before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
