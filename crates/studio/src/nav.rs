//! Back and forward: the documents a creator looked at, in order, as a browser keeps the pages
//! (Alt+Left / Alt+Right, the mouse's back and forward buttons, the two arrows of the top bar).
//!
//! A place is a document's tab, and for a map what was selected on it. Places are noted as they
//! come to the front, however they got there (a click on a tab, a link, *Go to anything*), so
//! nothing has to tell this list about them. Going back to a tab that was closed opens it again;
//! going somewhere new after going back drops the places ahead.

use eframe::egui;
use editor_core::workspace::Selection;

use crate::shell::Tab;

/// Places kept (the oldest leave first).
const MAX_PLACES: usize = 100;

/// One place the creator was.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub tab: Tab,
    /// A map's selection when it was left.
    pub sel: Vec<Selection>,
}

#[derive(Default)]
pub struct Nav {
    places: Vec<Place>,
    /// Where in `places` the creator is.
    at: usize,
}

impl Nav {
    /// Whether a tab is a place of its own: the documents, not the panels around them.
    pub fn counts(tab: &Tab) -> bool {
        !matches!(tab, Tab::Browser | Tab::Problems | Tab::History | Tab::Log)
    }

    /// The document `tab` is in front now: a new place unless it is the one the creator is at.
    /// `left`: the selection of the place being left (a map's), kept with it.
    pub fn visit(&mut self, tab: &Tab, left: Option<Vec<Selection>>) {
        if !Nav::counts(tab) || self.places.get(self.at).is_some_and(|p| p.tab == *tab) {
            return;
        }
        if let (Some(here), Some(sel)) = (self.places.get_mut(self.at), left) {
            here.sel = sel;
        }
        // (Somewhere new after going back: what was ahead is gone.)
        if !self.places.is_empty() {
            self.places.truncate(self.at + 1);
        }
        self.places.push(Place { tab: tab.clone(), sel: Vec::new() });
        let over = self.places.len().saturating_sub(MAX_PLACES);
        self.places.drain(..over);
        self.at = self.places.len() - 1;
    }

    /// The place before the one the creator is at (and moves there), with the one being left
    /// keeping `left` as its selection.
    pub fn back(&mut self, left: Option<Vec<Selection>>) -> Option<Place> {
        self.step(-1, left)
    }

    pub fn forward(&mut self, left: Option<Vec<Selection>>) -> Option<Place> {
        self.step(1, left)
    }

    fn step(&mut self, by: isize, left: Option<Vec<Selection>>) -> Option<Place> {
        let to = self.at.checked_add_signed(by).filter(|t| *t < self.places.len())?;
        if let (Some(here), Some(sel)) = (self.places.get_mut(self.at), left) {
            here.sel = sel;
        }
        self.at = to;
        Some(self.places[to].clone())
    }

    /// The places' tabs, oldest first.
    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.places.iter().map(|p| &p.tab)
    }

    /// Keeps the places whose entry in `keep` (one for each of [`Nav::tabs`]) is true: those that
    /// can't be gone to any more (a definition deleted, a map renamed) leave. The creator stays
    /// where they are (on the place before, when theirs left).
    pub fn keep(&mut self, keep: &[bool]) {
        let before = keep.iter().take(self.at + 1).filter(|k| !**k).count();
        let mut k = 0;
        self.places.retain(|_| {
            k += 1;
            keep.get(k - 1).copied().unwrap_or(true)
        });
        self.at = self.at.saturating_sub(before).min(self.places.len().saturating_sub(1));
    }

    pub fn can_back(&self) -> bool {
        self.at > 0 && !self.places.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.places.len()
    }

    /// The place `k` steps away (-1 = the one *Back* goes to), for the buttons' tooltips.
    pub fn peek(&self, by: isize) -> Option<&Place> {
        self.at.checked_add_signed(by).and_then(|t| self.places.get(t))
    }

    /// `K/N` for `status`: the place the creator is at (from 1) of how many.
    pub fn status(&self) -> String {
        if self.places.is_empty() {
            "0/0".into()
        } else {
            format!("{}/{}", self.at + 1, self.places.len())
        }
    }
}

/// A small button with a chevron drawn in it (the editor's font has no arrows): `forward` points
/// right. Named "Go back" / "Go forward" for tests; `hover` says where it goes.
pub fn arrow(ui: &mut egui::Ui, forward: bool, enabled: bool, hover: &str) -> egui::Response {
    let name = if forward { "Go forward" } else { "Go back" };
    let r = ui.add_enabled(enabled, egui::Button::new("").min_size(egui::vec2(22.0, 18.0))).on_hover_text(hover).on_disabled_hover_text(if forward { "Nowhere to go forward to" } else { "Nowhere to go back to" });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let color = if enabled { ui.visuals().widgets.style(&r).fg_stroke.color } else { ui.visuals().weak_text_color() };
    let c = r.rect.center();
    let (dx, dy) = (if forward { 2.5 } else { -2.5 }, 4.5);
    let stroke = egui::Stroke::new(1.8, color);
    ui.painter().line_segment([c + egui::vec2(-dx, -dy), c + egui::vec2(dx, 0.0)], stroke);
    ui.painter().line_segment([c + egui::vec2(dx, 0.0), c + egui::vec2(-dx, dy)], stroke);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_somewhere_new_after_going_back_drops_what_was_ahead() {
        let mut nav = Nav::default();
        for m in ["a", "b", "c"] {
            nav.visit(&Tab::Map(m.into()), None);
        }
        nav.visit(&Tab::Problems, None);
        assert_eq!(nav.status(), "3/3", "panels are no places");
        assert_eq!(nav.back(Some(vec![Selection::Entity(4)])).unwrap().tab, Tab::Map("b".into()));
        assert_eq!(nav.back(None).unwrap().tab, Tab::Map("a".into()));
        assert!(nav.back(None).is_none() && !nav.can_back());
        assert_eq!(nav.forward(None).unwrap().tab, Tab::Map("b".into()));
        assert_eq!(nav.peek(1).unwrap().sel, vec![Selection::Entity(4)], "c keeps what was selected on it");
        // (Coming to the place gone to is no visit.)
        nav.visit(&Tab::Map("b".into()), None);
        assert_eq!(nav.status(), "2/3");
        nav.visit(&Tab::Overview, None);
        assert_eq!(nav.status(), "3/3");
        assert!(!nav.can_forward());
        // (b was deleted: it leaves, the creator stays at the Overview.)
        nav.keep(&[true, false, true]);
        assert_eq!(nav.status(), "2/2");
        assert_eq!(nav.back(None).unwrap().tab, Tab::Map("a".into()));
    }
}
