//! The Play tab's *Messages*: what the running game had to say (`rustpg_engine::say`: bad data, an event that did nothing
//! and why), under the game beside its Console and its script errors: the kind, the text, and where it was as a link.
//! A game in its own window is another program: its log (`log.txt` beside its saves) is read instead.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui;
use rustpg_engine::say::{Kind, Line};

use crate::play::PlayAsk;

/// Lines of a log shown: its last ones.
const LOG_LINES: usize = 1000;

/// The list's own state: what of the messages is shown.
#[derive(Default)]
pub struct Messages {
    /// Only this kind (`None`: all).
    pub kind: Option<Kind>,
    /// The log of the game in its own window instead of this tab's game.
    pub own_window: bool,
    log: LogFile,
}

/// The log of a game in its own window, read again when it has changed.
#[derive(Default)]
struct LogFile {
    /// Where it is (`None`: `RUSTPG_LOG=0`).
    path: Option<PathBuf>,
    /// Its size and time when it was read.
    seen: Option<(u64, Option<SystemTime>)>,
    lines: Vec<String>,
}

impl LogFile {
    fn look(&mut self) {
        let now = self.path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| (m.len(), m.modified().ok()));
        if now == self.seen {
            return;
        }
        self.seen = now;
        let text = self.path.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        self.lines = lines[lines.len().saturating_sub(LOG_LINES)..].iter().map(|l| l.to_string()).collect();
    }
}

impl Messages {
    /// For a game of the project in this folder.
    pub fn of(project_dir: &std::path::Path) -> Messages {
        Messages { log: LogFile { path: rustpg_engine::say::log_path(&rustpg_engine::project::saves_dir_of(project_dir)), ..Default::default() }, ..Default::default() }
    }

    /// The game's lines that are shown, the newest last.
    fn shown<'a>(&self, lines: &'a [Line]) -> Vec<&'a Line> {
        lines.iter().filter(|l| self.kind.is_none_or(|k| l.kind == k)).collect()
    }

    /// The lines shown of the log of the game in its own window.
    fn log_shown(&self) -> Vec<&str> {
        let word = self.kind.map(|k| format!("[{}] ", k.prefix()));
        self.log.lines.iter().map(String::as_str).filter(|l| word.as_ref().is_none_or(|w| l.contains(w.as_str()))).collect()
    }

    /// The panel: `lines` are the running game's. Whether *Clear* was clicked.
    pub fn show(&mut self, ui: &mut egui::Ui, lines: &[Line], asks: &mut Vec<PlayAsk>) -> bool {
        let mut clear = false;
        if self.own_window {
            self.log.look();
            // (Its new lines come without a move of the pointer.)
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(if self.own_window { "Messages of the own window".to_string() } else { format!("Messages ({})", lines.len()) });
            let l = ui.label("Kind");
            egui::ComboBox::from_id_salt("message kind")
                .selected_text(self.kind.map_or("all", Kind::prefix))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind, None, "all");
                    let there = |k: &Kind| self.own_window || self.kind == Some(*k) || lines.iter().any(|l| l.kind == *k);
                    for k in Kind::ALL.iter().copied().filter(there).collect::<Vec<_>>() {
                        ui.selectable_value(&mut self.kind, Some(k), k.prefix());
                    }
                })
                .response
                .labelled_by(l.id);
            if ui.add_enabled(!self.own_window && !lines.is_empty(), egui::Button::new("Clear")).on_hover_text("Forgets the messages until now").clicked() {
                clear = true;
            }
            ui.toggle_value(&mut self.own_window, "From the own window").on_hover_text("What a game in its own window (Own window) said last, from its log file");
        });
        if self.own_window {
            if let Some(path) = &self.log.path {
                ui.weak(format!("Its log: {}", crate::shell::said_path(path)));
            }
            self.show_log(ui);
        } else {
            self.show_game(ui, lines, asks);
        }
        clear
    }

    fn show_game(&self, ui: &mut egui::Ui, lines: &[Line], asks: &mut Vec<PlayAsk>) {
        let shown = self.shown(lines);
        if shown.is_empty() {
            ui.weak(if lines.is_empty() { "None. What the game finds wrong while it runs is listed here: an event that names somebody who isn't there, a map that is missing." } else { "None of this kind." });
            return;
        }
        egui::ScrollArea::vertical().id_salt("messages").auto_shrink([false, false]).stick_to_bottom(true).show_rows(ui, ui.spacing().interact_size.y, shown.len(), |ui, rows| {
            for l in &shown[rows] {
                ui.horizontal(|ui| {
                    ui.weak(format!("{:.1} s", l.at)).on_hover_text("The game's play time");
                    let place = l.place.said();
                    if !place.is_empty() && ui.link(place).on_hover_text("Click: the script's function, the thing on its map, or the map").clicked() {
                        asks.push(PlayAsk::Said((*l).clone()));
                    }
                    let times = if l.times > 1 { format!(" ({} times)", l.times) } else { String::new() };
                    let text = format!("[{}] {}{times}", l.kind.prefix(), l.text);
                    ui.add(egui::Label::new(text.lines().next().unwrap_or("")).truncate()).on_hover_text(&text);
                });
            }
        });
    }

    fn show_log(&self, ui: &mut egui::Ui) {
        let shown = self.log_shown();
        if shown.is_empty() {
            ui.weak(match &self.log.path {
                None => "No log is written (RUSTPG_LOG=0).".to_string(),
                Some(_) if self.log.lines.is_empty() => "Nothing yet: Own window starts the game that writes it.".to_string(),
                Some(_) => "None of this kind.".to_string(),
            });
            return;
        }
        egui::ScrollArea::vertical().id_salt("log of the own window").auto_shrink([false, false]).stick_to_bottom(true).show_rows(ui, ui.text_style_height(&egui::TextStyle::Body), shown.len(), |ui, rows| {
            for l in &shown[rows] {
                ui.add(egui::Label::new(*l).truncate()).on_hover_text(*l);
            }
        });
    }

    /// `all|KIND:N` (what is shown and how many lines), `:ownwindow` behind it for the own window's log.
    pub fn status(&self, lines: &[Line]) -> String {
        let n = if self.own_window { self.log_shown().len() } else { self.shown(lines).len() };
        format!("{}:{n}{}", self.kind.map_or("all", Kind::prefix), if self.own_window { ":ownwindow" } else { "" })
    }
}

/// `playmessages`: the messages shown, a line each (`[playmessages] K: 12.3 s  village, Mira  [events] …`), then their status;
/// `on|off` shows the panel, `kind KIND|-`, `clear`, `ownwindow on|off`, `K` goes to the K-th's place (its link).
pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    let Some(p) = shell.play.as_mut() else { return "failed: no game is running".into() };
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match (arg(0), arg(1)) {
        ("on" | "off", _) => p.bar.show_messages = arg(0) == "on",
        ("kind", "-") => p.messages.kind = None,
        ("kind", word) => match Kind::named(word) {
            Some(k) => p.messages.kind = Some(k),
            None => return format!("failed: no kind '{word}'"),
        },
        ("clear", _) => p.clear_said(),
        ("ownwindow", on) => p.messages.own_window = on != "off",
        ("", _) => {
            p.messages.log.look();
            let lines = p.said();
            let mut out: Vec<String> = if p.messages.own_window {
                p.messages.log_shown().iter().enumerate().map(|(k, l)| format!("{}: {l}", k + 1)).collect()
            } else {
                p.messages.shown(&lines).iter().enumerate().map(|(k, l)| format!("{}: {}", k + 1, l.whole())).collect()
            };
            out.push(p.messages.status(&lines));
            return out.join("\n[playmessages] ");
        }
        (k, _) => {
            let lines = p.said();
            let Some(line) = k.parse::<usize>().ok().and_then(|k| p.messages.shown(&lines).get(k.wrapping_sub(1)).map(|l| (*l).clone())) else {
                return format!("failed: no message {k}: a number, on, off, kind, clear, ownwindow");
            };
            shell.play_asked(PlayAsk::Said(line));
            return "gone to".into();
        }
    }
    p.messages.log.look();
    p.messages.status(&p.said())
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use rustpg_engine::say::Place;

    struct State {
        list: Messages,
        lines: Vec<Line>,
        asks: Vec<PlayAsk>,
        cleared: bool,
    }

    fn harness(list: Messages, lines: Vec<Line>) -> Harness<'static, State> {
        let state = State { list, lines, asks: Vec::new(), cleared: false };
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 240.0)).build_ui_state(|ui, s: &mut State| s.cleared |= s.list.show(ui, &s.lines, &mut s.asks), state);
        h.run();
        h
    }

    /// The running game's messages: the newest last, one kind of them, the place as a link, and *Clear*.
    #[test]
    fn the_games_messages_are_listed_filtered_and_lead_to_their_place() {
        let line = |kind, text: &str, at, times, place| Line { kind, text: text.into(), at, times, place };
        let mira = Place { map: "village".into(), thing: Some((7, "Mira".into())), function: String::new() };
        let lines = vec![line(Kind::Defs, "items.ron: unread", 0.0, 1, Place::default()), line(Kind::Events, "Show emotion: no character 'x'", 12.34, 3, mira.clone())];
        let mut h = harness(Messages::default(), lines);
        assert!(h.query_by_label("Messages (2)").is_some());
        let first = h.get_by_label("[defs] items.ron: unread").rect().top();
        let last = h.get_by_label("[events] Show emotion: no character 'x' (3 times)").rect().top();
        assert!(first < last, "the newest last: {first} {last}");
        assert!(h.query_by_label("12.3 s").is_some());
        h.get_by_label("village, Mira").click();
        h.run();
        assert!(matches!(&h.state().asks[..], [PlayAsk::Said(l)] if l.place == mira));
        // One kind: chosen from those there are.
        h.get_by_label("Kind").click();
        h.run();
        assert!(h.query_by_label("travel").is_none());
        h.get_by_label("events").click();
        h.run();
        assert_eq!(h.state().list.kind, Some(Kind::Events));
        assert!(h.query_by_label("[defs] items.ron: unread").is_none() && h.query_by_label("village, Mira").is_some());
        assert_eq!(h.state().list.status(&h.state().lines), "events:1");
        h.get_by_label("Clear").click();
        h.run();
        assert!(h.state().cleared);
        h.state_mut().lines.clear();
        h.run();
        assert!(h.query_by_label("Messages (0)").is_some());
    }

    /// The log of a game in its own window, read as it grows.
    #[test]
    fn the_own_windows_log_is_read() {
        let path = std::env::temp_dir().join(format!("rustpg-playmessages-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let list = Messages { own_window: true, log: LogFile { path: Some(path.clone()), ..Default::default() }, ..Default::default() };
        let mut h = harness(list, Vec::new());
        assert!(h.query_by_label("Nothing yet: Own window starts the game that writes it.").is_some());
        assert!(h.query_by_label(&format!("Its log: {}", crate::shell::said_path(&path))).is_some(), "where it is");
        std::fs::write(&path, "Glen: R(ust)PG\n1.0 s  village  [events] nobody\n2.0 s  [fx] none\n").unwrap();
        h.run();
        assert!(h.query_by_label("Glen: R(ust)PG").is_some() && h.query_by_label("2.0 s  [fx] none").is_some());
        h.state_mut().list.kind = Some(Kind::Events);
        h.run();
        assert!(h.query_by_label("1.0 s  village  [events] nobody").is_some() && h.query_by_label("2.0 s  [fx] none").is_none());
        assert_eq!(h.state().list.status(&[]), "events:1:ownwindow");
        let _ = std::fs::remove_file(path);
    }
}
