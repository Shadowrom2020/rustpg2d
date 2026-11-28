//! The dock's arrangement kept: where the panels are (the Project browser, Problems and History)
//! and how large, written into the editor's settings when it changes and read when the editor
//! starts with a project. Which documents are open is not kept: the documents' place is (one
//! Overview stands there). A layout that can't be read, or lacks the Project browser or the
//! documents' place, is the first one again, without a word. *View › Reset layout* puts it back.

use egui_dock::{DockState, NodeIndex};

use crate::shell::Tab;

/// The name a document has in a kept layout (any document: they are left out).
const DOC: &str = "documents";

/// The dock as the editor starts it: documents in the middle, the browser left, problems and
/// history below (with a project: without one there is nothing to check or undo).
pub fn first(project_open: bool) -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::Overview]);
    let surface = dock.main_surface_mut();
    let [center, _left] = surface.split_left(NodeIndex::root(), 0.2, vec![Tab::Browser]);
    if project_open {
        surface.split_below(center, 0.72, vec![Tab::Problems, Tab::History]);
    }
    dock
}

/// A panel's name in a kept layout, or `DOC` for any document.
fn kept_name(tab: &Tab) -> String {
    match tab {
        Tab::Browser | Tab::Problems | Tab::History => tab.name(),
        _ => DOC.into(),
    }
}

/// The layout as text for the settings: the documents of a group as one name, without what
/// changes while working (the rectangles drawn, which tab is in front, the tab bar's scroll,
/// which group has the keyboard), so the text changes only when the panels are moved or resized.
pub fn to_text(dock: &DockState<Tab>) -> String {
    let Ok(mut v) = serde_json::to_value(dock.map_tabs(kept_name)) else { return String::new() };
    tidy(&mut v);
    serde_json::to_string(&v).unwrap_or_default()
}

/// Leaves out what [`to_text`] doesn't keep (egui_dock fills it in again when it is read).
fn tidy(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            for key in ["rect", "viewport", "scroll", "active", "focused_node", "focused_surface"] {
                map.remove(key);
            }
            if let Some(serde_json::Value::Array(tabs)) = map.get_mut("tabs") {
                let mut doc = false;
                tabs.retain(|t| t.as_str() != Some(DOC) || !std::mem::replace(&mut doc, true));
            }
            map.values_mut().for_each(tidy);
        }
        serde_json::Value::Array(list) => list.iter_mut().for_each(tidy),
        _ => {}
    }
}

/// A kept layout as a dock: the panels in their places, one Overview where the documents were.
pub fn from_text(text: &str) -> Option<DockState<Tab>> {
    let kept: DockState<String> = serde_json::from_str(text).ok()?;
    let mut doc = false;
    let dock = kept.filter_map_tabs(|name| match name.as_str() {
        "project" => Some(Tab::Browser),
        "problems" => Some(Tab::Problems),
        "history" => Some(Tab::History),
        DOC if !doc => {
            doc = true;
            Some(Tab::Overview)
        }
        _ => None,
    });
    // (Without the browser or a place for documents it is no layout to work in.)
    (dock.find_tab(&Tab::Browser).is_some() && dock.find_tab(&Tab::Overview).is_some()).then_some(dock)
}

/// The first layout again, with the documents that are open now in its middle.
pub fn reset(dock: &DockState<Tab>, project_open: bool) -> DockState<Tab> {
    let mut fresh = first(project_open);
    let docs: Vec<Tab> = dock.iter_all_tabs().map(|(_, t)| t.clone()).filter(|t| !matches!(t, Tab::Browser | Tab::Problems | Tab::History | Tab::Overview)).collect();
    if let Some(at) = fresh.find_tab(&Tab::Overview) {
        fresh.set_focused_node_and_surface(at.node_path());
        for t in docs {
            fresh.push_to_focused_leaf(t);
        }
    }
    fresh
}

/// Watches the dock and writes its layout into the settings when it changed (the window's; a
/// test's dock writes nothing).
#[derive(Default)]
pub struct Keeper {
    pub kept: bool,
    /// What the settings hold.
    saved: String,
    /// When the dock was looked at last (the window's clock).
    looked: f64,
}

impl Keeper {
    /// The window's: the layout in the settings now.
    pub fn restored() -> Keeper {
        Keeper { kept: true, saved: editor_core::files::load_settings().layout, looked: 0.0 }
    }

    /// The kept layout for a window with a project (`None`: the first one).
    pub fn layout(&self) -> Option<DockState<Tab>> {
        if self.kept && !self.saved.is_empty() {
            from_text(&self.saved)
        } else {
            None
        }
    }

    /// Looks at the dock now and then (not while a button is held: a panel being dragged) and
    /// writes its layout when it changed. Only with a project: without one there are fewer panels.
    pub fn tick(&mut self, now: f64, dragging: bool, dock: &DockState<Tab>, project_open: bool) {
        if !self.kept || !project_open || dragging || now - self.looked < 1.0 {
            return;
        }
        self.looked = now;
        let text = to_text(dock);
        if text != self.saved && !text.is_empty() {
            self.write(text);
        }
    }

    /// Forgets the layout: the first one from now on.
    pub fn forget(&mut self) {
        self.write(String::new());
    }

    fn write(&mut self, text: String) {
        self.saved = text;
        if self.kept {
            let mut s = editor_core::files::load_settings();
            s.layout = self.saved.clone();
            editor_core::files::save_settings(&s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::refactor::RefKind;

    #[test]
    fn a_layout_is_kept_without_its_documents_and_a_bad_one_is_the_first() {
        let mut dock = first(true);
        // Documents beside the Overview, the browser's share made larger.
        let at = dock.find_tab(&Tab::Overview).unwrap();
        dock.set_focused_node_and_surface(at.node_path());
        dock.push_to_focused_leaf(Tab::Map("village".into()));
        dock.push_to_focused_leaf(Tab::Def(RefKind::Item, "potion".into()));
        if let egui_dock::Node::Vertical(split) | egui_dock::Node::Horizontal(split) = &mut dock.main_surface_mut()[NodeIndex::root()] {
            split.fraction = 0.35;
        }
        let text = to_text(&dock);
        assert!(!text.contains("village") && !text.contains("potion"), "{text}");
        let back = from_text(&text).unwrap();
        let tabs: Vec<Tab> = back.iter_all_tabs().map(|(_, t)| t.clone()).collect();
        assert_eq!(tabs.len(), 4, "{tabs:?}");
        let share = |d: &DockState<Tab>| match &d.main_surface()[NodeIndex::root()] {
            egui_dock::Node::Vertical(split) | egui_dock::Node::Horizontal(split) => split.fraction,
            _ => 0.0,
        };
        assert!((share(&back) - 0.35).abs() < 0.001, "the browser's share is kept: {}", share(&back));
        // What isn't a layout is none.
        assert!(from_text("").is_none() && from_text("{\"surfaces\":[]}").is_none() && from_text("not json").is_none());
        // Reset: the first layout with the documents in it.
        let fresh = reset(&dock, true);
        assert!(fresh.find_tab(&Tab::Map("village".into())).is_some() && fresh.find_tab(&Tab::Problems).is_some());
        assert_eq!(to_text(&fresh), to_text(&first(true)));
    }
}
