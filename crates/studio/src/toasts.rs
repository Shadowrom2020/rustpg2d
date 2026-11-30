//! Toasts: what a step that changes much did, said at the bottom right for a few seconds, with
//! **Undo** on it while that step is still the latest of the history; a refusal in red.
//!
//! The rule for which steps get one: those made by a **command** (the menus, the palette, a
//! definition's buttons, a script's command lines: `Shell::run`) and by the buttons that change
//! several things at once and say so here ([`say`]: a fix from the Problems list, assets added
//! from the library, a pack installed or taken into the project, the clean-up, a flag renamed
//! everywhere, a change to several definitions). Typing into a form, a tool on a map, a handle
//! in a workshop make none: the status line says those, and Ctrl+Z is at hand.

use eframe::egui;
use editor_core::Workspace;

/// Seconds a toast stays (while the pointer isn't on it).
const LIFE: f64 = 6.0;
/// Toasts shown at once (the oldest goes).
const MAX: usize = 3;

thread_local! {
    /// What was said since the window looked last: (text, a refusal).
    static SAID: std::cell::RefCell<Vec<(String, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A toast for what was just done (with *Undo* when it made a step of the history). For the
/// places that change much without a command.
pub fn say(text: impl Into<String>) {
    SAID.with_borrow_mut(|s| s.push((text.into(), false)));
}

/// A toast in red: something was refused or failed.
pub fn refuse(text: impl Into<String>) {
    SAID.with_borrow_mut(|s| s.push((text.into(), true)));
}

/// Which step of the history a toast can undo: it is undone only while it is the latest.
#[derive(Clone, Debug, PartialEq)]
struct Mark {
    made: u64,
    done: usize,
    label: String,
}

impl Mark {
    fn now(ws: &Workspace) -> Option<Mark> {
        let last = ws.timeline.done.last()?;
        Some(Mark { made: ws.timeline.made, done: ws.timeline.done.len(), label: last.label.clone() })
    }
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    undo: Option<Mark>,
    /// The window's clock when it was shown first, or the pointer last left it (0: not shown yet).
    since: f64,
    id: u64,
}

/// What the creator asked of a toast.
pub enum Want {
    /// Undo its step (the latest).
    Undo,
}

#[derive(Default)]
pub struct Toasts {
    pub list: Vec<Toast>,
    next: u64,
    /// The history's count of new changes at the last look.
    made: u64,
}

impl Toasts {
    /// For a window around `ws`: the steps it has are no news.
    pub fn around(ws: &Workspace) -> Toasts {
        Toasts { made: ws.timeline.made, ..Default::default() }
    }

    fn push(&mut self, text: String, error: bool, undo: Option<Mark>) {
        let text = text.lines().next().unwrap_or_default().to_string();
        if text.is_empty() {
            return;
        }
        // (The same thing said again is one toast, shown afresh.)
        self.list.retain(|t| t.text != text);
        self.next += 1;
        self.list.push(Toast { text, error, undo, since: 0.0, id: self.next });
        let over = self.list.len().saturating_sub(MAX);
        self.list.drain(..over);
    }

    /// A command ran: a toast when it made a step (`made_before`: the history's count before
    /// it), or when it was refused.
    pub fn command(&mut self, ws: &Workspace, made_before: u64, result: &Result<String, String>) {
        match result {
            Ok(said) if ws.timeline.made != made_before => self.push(said.clone(), false, Mark::now(ws)),
            Ok(_) => {}
            // (The status line says it with the command's title: "Delete definition: …".)
            Err(e) => self.push(if ws.status.0.ends_with(e.as_str()) { ws.status.0.clone() } else { e.clone() }, true, None),
        }
        self.made = ws.timeline.made;
    }

    /// Takes in what was said ([`say`]) since the last look; each frame, after the history
    /// noted the steps made meanwhile (one of them is what was said).
    pub fn frame(&mut self, ws: &Workspace) {
        let said = SAID.with_borrow_mut(std::mem::take);
        let stepped = ws.timeline.made != self.made;
        for (text, error) in said {
            let undo = (stepped && !error).then(|| Mark::now(ws)).flatten();
            self.push(text, error, undo);
        }
        self.made = ws.timeline.made;
    }

    /// Whether a toast's *Undo* still undoes its step.
    fn undoable(t: &Toast, ws: &Workspace) -> bool {
        t.undo.is_some() && t.undo == Mark::now(ws)
    }

    /// The toasts that show, newest last: `TEXT[ (undo)][ (refused)]`, for scripts.
    pub fn status(&self, ws: &Workspace) -> Vec<String> {
        self.list.iter().map(|t| format!("{}{}{}", t.text, if Self::undoable(t, ws) { " (undo)" } else { "" }, if t.error { " (refused)" } else { "" })).collect()
    }

    /// The newest toast's *Undo*, as its button: true when there was one to press.
    pub fn undo_newest(&mut self, ws: &Workspace) -> bool {
        match self.list.last() {
            Some(t) if Self::undoable(t, ws) => {
                self.list.pop();
                true
            }
            _ => false,
        }
    }

    /// Draws the toasts at the bottom right, above the status bar. They take no keys: the
    /// keyboard stays where it was.
    pub fn show(&mut self, ctx: &egui::Context, ws: &Workspace) -> Option<Want> {
        let now = ctx.input(|i| i.time);
        for t in &mut self.list {
            if t.since == 0.0 {
                t.since = now;
            }
        }
        self.list.retain(|t| now - t.since < LIFE);
        if self.list.is_empty() {
            return None;
        }
        // (Something is counting down: the window is drawn again when the oldest is due.)
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let mut want = None;
        let (mut close, mut hovered) = (None, Vec::new());
        egui::Area::new(egui::Id::unique("toasts")).anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -34.0]).order(egui::Order::Foreground).interactable(true).show(ctx, |ui| {
            ui.set_max_width(380.0);
            // (Newest at the bottom, nearest the status bar.)
            for t in &self.list {
                let frame = egui::Frame::popup(ui.style()).stroke(if t.error { egui::Stroke::new(1.0, ui.visuals().error_fg_color) } else { ui.visuals().window_stroke });
                let r = frame
                    .show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if cross(ui, "Close the message").clicked() {
                                    close = Some(t.id);
                                }
                                if Self::undoable(t, ws) {
                                    let r = ui.button("Undo").on_hover_text(format!("Takes back: {}", t.undo.as_ref().map_or("", |m| m.label.as_str())));
                                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Undo: {}", t.text)));
                                    if r.clicked() {
                                        want = Some(Want::Undo);
                                        close = Some(t.id);
                                    }
                                }
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    let text = egui::RichText::new(editor_core::files::said_text(&t.text));
                                    ui.add(egui::Label::new(if t.error { text.color(ui.visuals().error_fg_color) } else { text }).wrap());
                                });
                            });
                        });
                    })
                    .response;
                if r.contains_pointer() {
                    hovered.push(t.id);
                }
                ui.add_space(4.0);
            }
        });
        // (Read while the pointer rests on it: its time starts again when the pointer leaves.)
        for t in &mut self.list {
            if hovered.contains(&t.id) {
                t.since = now;
            }
        }
        if let Some(id) = close {
            self.list.retain(|t| t.id != id);
        }
        want
    }
}

/// A small button with an x drawn in it (named for tests).
fn cross(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let r = ui.add(egui::Button::new("").frame(false).min_size(egui::vec2(16.0, 16.0))).on_hover_text("Close");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let (c, d) = (r.rect.center(), 3.5);
    let stroke = egui::Stroke::new(1.5, ui.visuals().widgets.style(&r).fg_stroke.color);
    ui.painter().line_segment([c + egui::vec2(-d, -d), c + egui::vec2(d, d)], stroke);
    ui.painter().line_segment([c + egui::vec2(-d, d), c + egui::vec2(d, -d)], stroke);
    r
}
