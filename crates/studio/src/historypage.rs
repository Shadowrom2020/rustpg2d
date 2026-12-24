//! The History panel: every change of the project, newest first, with *Undo* and *Redo*.

use eframe::egui;

use crate::shell::{Ask, Viewer};

impl Viewer<'_> {
    pub(crate) fn history(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.ws.can_undo(), egui::Button::new("Undo")).clicked() {
                self.asks.push(Ask::Run("edit.undo".into()));
            }
            if ui.add_enabled(self.ws.can_redo(), egui::Button::new("Redo")).clicked() {
                self.asks.push(Ask::Run("edit.redo".into()));
            }
        });
        ui.separator();
        for c in self.ws.timeline.undone.iter() {
            ui.weak(format!("(undone) {} · {}", c.label, c.at.describe()));
        }
        for c in self.ws.timeline.done.iter().rev() {
            ui.label(format!("{} · {}", c.label, c.at.describe()));
        }
        if self.ws.timeline.done.is_empty() && self.ws.timeline.undone.is_empty() {
            ui.weak("Nothing was changed yet. Every change shows here, newest first, and can be undone.");
        }
    }
}
