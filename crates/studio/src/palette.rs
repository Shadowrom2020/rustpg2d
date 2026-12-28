//! The palette over the window: every command (Ctrl+Shift+P) and *Go to anything* (Ctrl+P).

use eframe::egui;
use editor_core::commands::COMMANDS;
use editor_core::search::Target;

use crate::shell::Shell;

/// The palette over the window: commands (Ctrl+Shift+P) or *Go to anything* (Ctrl+P).
#[derive(Default)]
pub struct Palette {
    pub open: Option<PaletteKind>,
    pub text: String,
    sel: usize,
    focus: bool,
    /// The answer of the command run last from the palette, shown until it closes.
    pub answer: Option<Result<String, String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    Commands,
    Search,
}

/// What Enter does on a palette entry.
pub enum PaletteHit {
    /// A command, and whether it takes words.
    Command(&'static str, bool),
    Go(Target),
}

impl Shell {
    pub fn open_palette(&mut self, kind: PaletteKind, text: &str) {
        self.palette = Palette { open: Some(kind), text: text.to_string(), sel: 0, focus: true, answer: None };
    }

    /// The entries the palette shows for its text: (label, detail, what Enter does).
    pub fn palette_entries(&mut self) -> Vec<(String, String, PaletteHit)> {
        let text = self.palette.text.clone();
        match self.palette.open {
            Some(PaletteKind::Commands) => {
                let word = text.split_whitespace().next().unwrap_or_default().to_lowercase();
                let typed_args = text.contains(' ');
                COMMANDS
                    .iter()
                    .filter(|c| if typed_args { c.id == word } else { word.is_empty() || c.id.contains(&word) || c.title.to_lowercase().contains(&word) })
                    .map(|c| {
                        let params = if c.params.is_empty() { String::new() } else { format!(" <{}>", c.params.join("> <")) };
                        // (With its shortcut as the creator has it.)
                        let keys = self.prefs.key(c.id);
                        let keys = if keys.is_empty() { keys } else { format!("{keys}  ") };
                        (format!("{}{params}", c.title), format!("{}  {keys}{}", c.id, c.help), PaletteHit::Command(c.id, !c.params.is_empty()))
                    })
                    .collect()
            }
            Some(PaletteKind::Search) => self.ws.search(&text).into_iter().map(|h| (h.label.clone(), format!("{} · {}", h.what.name(), h.detail), PaletteHit::Go(h.target))).collect(),
            None => Vec::new(),
        }
    }

    /// Enter on the palette's entry `k`. True when the palette is done.
    pub fn palette_pick(&mut self, k: usize) -> bool {
        let entries = self.palette_entries();
        let Some((_, _, hit)) = entries.into_iter().nth(k) else { return false };
        match hit {
            PaletteHit::Go(target) => {
                self.go_to(&target);
                true
            }
            PaletteHit::Command(id, needs_words) => {
                let typed = self.palette.text.trim().to_string();
                let has_words = typed.split_whitespace().count() > 1 && typed.starts_with(id);
                if needs_words && !has_words {
                    // The command's id goes into the field for its words to follow.
                    self.palette.text = format!("{id} ");
                    self.palette.focus = true;
                    return false;
                }
                let line = if has_words { typed } else { id.to_string() };
                let r = self.run(&line);
                let done = r.is_ok() && r.as_ref().is_ok_and(|m| !m.contains('\n'));
                self.palette.answer = Some(r);
                done
            }
        }
    }

    pub(crate) fn palette_ui(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.palette.open else { return };
        let entries = self.palette_entries();
        let (down, up, enter) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter)));
        if down {
            self.palette.sel = (self.palette.sel + 1).min(entries.len().saturating_sub(1));
        }
        if up {
            self.palette.sel = self.palette.sel.saturating_sub(1);
        }
        self.palette.sel = self.palette.sel.min(entries.len().saturating_sub(1));
        let mut pick = enter.then_some(self.palette.sel);
        egui::Area::new(egui::Id::unique("palette")).anchor(egui::Align2::CENTER_TOP, [0.0, 70.0]).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(620.0);
                let hint = match kind {
                    PaletteKind::Commands => "Do anything: type a command",
                    PaletteKind::Search => "Go to anything: maps, definitions, functions, characters, zones, dialog lines",
                };
                let r = ui.add(egui::TextEdit::singleline(&mut self.palette.text).hint_text(hint).desired_width(f32::INFINITY));
                if std::mem::take(&mut self.palette.focus) {
                    r.request_focus();
                }
                if r.changed() {
                    self.palette.sel = 0;
                    self.palette.answer = None;
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for (k, (label, detail, _)) in entries.iter().enumerate().take(60) {
                        let text = egui::RichText::new(label).strong();
                        let row = ui.selectable_label(k == self.palette.sel, text).on_hover_text(detail);
                        ui.weak(detail);
                        if row.clicked() {
                            pick = Some(k);
                        }
                    }
                    if entries.is_empty() && !self.palette.text.trim().is_empty() {
                        ui.weak("Nothing found");
                    }
                });
                if let Some(a) = &self.palette.answer {
                    ui.separator();
                    match a {
                        Ok(m) => ui.label(m),
                        Err(e) => ui.colored_label(ui.visuals().error_fg_color, e),
                    };
                }
            });
        });
        if let Some(k) = pick {
            if self.palette_pick(k) {
                self.palette.open = None;
            }
        }
    }
}
