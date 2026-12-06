//! The dock's arrangement kept: where the panels are (the Project browser, Problems and History)
//! and how large, the windows tabs were torn off into (where they stand and what they show), and
//! the pinned tabs. Written into the editor's settings when it changes, for the project (each
//! project keeps its own) and as the editor's (the start for a project that has none yet); read
//! when a project opens. Which documents are open in the main window is not kept: the
//! documents' place is (one Overview stands there), and the pinned tabs, which come back with
//! the project. A layout that can't be read, or lacks the Project browser, is the first one
//! again, without a word. *View › Reset layout* puts it back.
//!
//! Presets (*Window* menu): the editor's own arrangements (`PRESETS`) and the creator's, saved
//! under a name in the editor's settings.

use eframe::egui;
use egui_dock::{DockState, NodeIndex};

use crate::shell::Tab;

/// The name a document has in a kept layout (any document not kept by name: they are left out).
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

/// The editor's own arrangements: name and what it is for.
pub const PRESETS: &[(&str, &str)] = &[
    ("Standard", "The Project browser at the left, the documents in the middle, Problems and History below"),
    ("Maps", "As much room for a map as there is: a narrow browser, a low strip of Problems and History"),
    ("Writing", "Scripts, dialogs and quests: the documents in the middle, the manual and Problems at the right"),
    ("Wide", "The documents across the whole window: the browser, Problems and History share a narrow column at the left"),
];

/// A preset by its name (`None`: there is none of that name). Without a project there are no
/// Problems and History.
pub fn preset(name: &str, project_open: bool) -> Option<DockState<Tab>> {
    let below = |project_open: bool| if project_open { vec![Tab::Problems, Tab::History] } else { Vec::new() };
    let dock = match name.to_lowercase().as_str() {
        "standard" => first(project_open),
        "maps" => {
            let mut dock = DockState::new(vec![Tab::Overview]);
            let surface = dock.main_surface_mut();
            let [center, _] = surface.split_left(NodeIndex::root(), 0.14, vec![Tab::Browser]);
            if project_open {
                surface.split_below(center, 0.84, below(true));
            }
            dock
        }
        "writing" => {
            let mut dock = DockState::new(vec![Tab::Overview]);
            let surface = dock.main_surface_mut();
            let [center, _] = surface.split_left(NodeIndex::root(), 0.18, vec![Tab::Browser]);
            let mut right = vec![Tab::Help];
            right.extend(below(project_open));
            surface.split_right(center, 0.66, right);
            dock
        }
        "wide" => {
            let mut dock = DockState::new(vec![Tab::Overview]);
            let mut column = vec![Tab::Browser];
            column.extend(below(project_open));
            dock.main_surface_mut().split_left(NodeIndex::root(), 0.16, column);
            dock
        }
        _ => return None,
    };
    Some(dock)
}

/// A panel's name in a kept layout (the manual counts as one: the *Writing* layout has it at the
/// side), a document's when `by_name` (pinned, or in a torn-off window), else `DOC`.
fn kept_name(tab: &Tab, by_name: bool) -> String {
    match tab {
        Tab::Browser | Tab::Problems | Tab::History | Tab::Log | Tab::Help => tab.name(),
        _ if by_name => tab.name(),
        _ => DOC.into(),
    }
}

/// A dock as data for the settings, without what changes while working (the rectangles drawn,
/// which tab is in front, the tab bar's scroll, which group has the keyboard), so the text
/// changes only when the panels are moved or resized.
fn dock_value(dock: &DockState<Tab>, by_name: &dyn Fn(&Tab) -> bool) -> serde_json::Value {
    let mut v = serde_json::to_value(dock.map_tabs(|t| kept_name(t, by_name(t)))).unwrap_or_default();
    tidy(&mut v);
    v
}

/// A window torn off, as kept: what it shows and where it stood.
pub struct Window<'a> {
    pub dock: &'a DockState<Tab>,
    pub rect: Option<egui::Rect>,
}

/// The layout as text for the settings: the main window's dock (its documents as one name,
/// the pinned ones by theirs), every window torn off with what it shows and where, the pinned
/// tabs.
pub fn to_text(dock: &DockState<Tab>, windows: &[Window], pinned: &[Tab]) -> String {
    let is_pinned = |t: &Tab| pinned.contains(t);
    // `{"dock": …, "windows": [{"dock": …, "rect": [x, y, w, h]}], "pinned": [names]}`
    let windows: Vec<serde_json::Value> = windows.iter().map(|w| serde_json::json!({"dock": dock_value(w.dock, &|_| true), "rect": w.rect.map(|r| [r.min.x, r.min.y, r.width(), r.height()])})).collect();
    let pinned: Vec<String> = pinned.iter().map(Tab::name).collect();
    serde_json::json!({"dock": dock_value(dock, &is_pinned), "windows": windows, "pinned": pinned}).to_string()
}

/// Leaves out what [`to_text`] doesn't keep (egui_dock fills it in again when it is read).
fn tidy(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            for key in ["rect", "viewport", "scroll", "active", "focused_node", "focused_surface", "translations"] {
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

/// A layout read back: the main window's dock, the windows to tear off again, the pinned tabs.
pub struct Arrangement {
    pub dock: DockState<Tab>,
    pub windows: Vec<(DockState<Tab>, Option<egui::Rect>)>,
    pub pinned: Vec<Tab>,
}

/// A kept dock as tabs: panels by their names, the rest through `resolve` (what can't be
/// resolved any more, a map deleted, is left out); `doc` stands for the documents' place.
fn dock_of(v: serde_json::Value, doc: Option<&Tab>, resolve: &dyn Fn(&str) -> Option<Tab>) -> Option<DockState<Tab>> {
    let kept: DockState<String> = serde_json::from_value(v).ok()?;
    let mut placed = false;
    Some(kept.filter_map_tabs(|name| match name.as_str() {
        "project" => Some(Tab::Browser),
        "problems" => Some(Tab::Problems),
        "history" => Some(Tab::History),
        "log" => Some(Tab::Log),
        "help" => Some(Tab::Help),
        DOC => doc.filter(|_| !std::mem::replace(&mut placed, true)).cloned(),
        other => resolve(other),
    }))
}

/// A kept layout as docks. `resolve` gives the tab of a document's name (`None` when it is
/// gone, or isn't to come back: another project's). Old layouts (a dock alone) are read too.
pub fn from_text(text: &str, resolve: &dyn Fn(&str) -> Option<Tab>) -> Option<Arrangement> {
    let mut v: serde_json::Value = serde_json::from_str(text).ok()?;
    // (A layout as 0.36's first builds kept it: the dock alone.)
    if v.get("surfaces").is_some() {
        v = serde_json::json!({ "dock": v });
    }
    let pinned: Vec<Tab> = v.get("pinned").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|n| resolve(n.as_str()?)).collect();
    // (The documents' place holds the Overview, unless the Overview is pinned somewhere.)
    let named_overview = pinned.contains(&Tab::Overview);
    let dock = dock_of(v.get_mut("dock")?.take(), (!named_overview).then_some(&Tab::Overview), resolve)?;
    let rect_of = |r: &serde_json::Value| -> Option<egui::Rect> {
        let n: Vec<f32> = r.as_array()?.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
        (n.len() == 4).then(|| egui::Rect::from_min_size(egui::pos2(n[0], n[1]), egui::vec2(n[2], n[3])))
    };
    let windows: Vec<(DockState<Tab>, Option<egui::Rect>)> = v
        .get_mut("windows")
        .and_then(|w| w.as_array_mut())
        .map(std::mem::take)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|mut w| Some((dock_of(w.get_mut("dock")?.take(), None, resolve)?, w.get("rect").and_then(rect_of))))
        .filter(|(d, _)| d.iter_all_tabs().next().is_some())
        .collect();
    // (Without the browser, or with nothing in the main window, it is no layout to work in.)
    let browser = dock.find_tab(&Tab::Browser).is_some() || windows.iter().any(|(d, _)| d.find_tab(&Tab::Browser).is_some());
    (browser && dock.iter_all_tabs().next().is_some()).then_some(Arrangement { dock, windows, pinned })
}

/// `fresh` with the documents that are open in `dock` now in its documents' place (where the
/// Overview is, else the first group).
pub fn with_documents(mut fresh: DockState<Tab>, dock: &DockState<Tab>) -> DockState<Tab> {
    let docs: Vec<Tab> = dock.iter_all_tabs().map(|(_, t)| t.clone()).filter(|t| fresh.find_tab(t).is_none() && !matches!(t, Tab::Browser | Tab::Problems | Tab::History | Tab::Log)).collect();
    match fresh.find_tab(&Tab::Overview) {
        Some(at) => fresh.set_focused_node_and_surface(at.node_path()),
        None => {
            let first = fresh.iter_leaves().next().map(|(p, _)| p);
            if let Some(path) = first {
                fresh.set_focused_node_and_surface(path);
            }
        }
    }
    for t in docs {
        fresh.push_to_focused_leaf(t);
    }
    fresh
}

/// The first layout again, with the documents that are open now in its middle.
pub fn reset(dock: &DockState<Tab>, project_open: bool) -> DockState<Tab> {
    with_documents(first(project_open), dock)
}

/// Gives the group of panels holding `tab` (in the main window) `share` of the split it stands in
/// (0.05 to 0.95 of that split's width or height): the divider beside it moved by the panel's name,
/// whatever the window's size (the script's `panel NAME SHARE`). Says what it did, or why not.
pub fn set_share(dock: &mut DockState<Tab>, tab: &Tab, share: f32) -> Result<String, String> {
    if !share.is_finite() {
        return Err("a share is a number from 0.05 to 0.95".into());
    }
    let share = share.clamp(0.05, 0.95);
    let (node, _) = dock.find_main_surface_tab(tab).ok_or("it isn't in the main window")?;
    let parent = node.parent().ok_or("it fills the main window alone: there is no divider beside it")?;
    match &mut dock.main_surface_mut()[parent] {
        egui_dock::Node::Vertical(split) | egui_dock::Node::Horizontal(split) => {
            // (The fraction is the first side's: left or top.)
            split.fraction = if node.is_left() { share } else { 1.0 - share };
            Ok(format!("{share:.2} of its split"))
        }
        _ => Err("its group stands in no split".into()),
    }
}

/// The arrangements in the editor's settings: the editor's last (the start for a project that
/// has none of its own), each project's, the creator's named ones, and each project's documents
/// worked on last.
#[derive(Default)]
pub struct Keeper {
    /// The window's: changes are written into the editor's settings (a test's dock writes nothing).
    pub kept: bool,
    /// The editor's layout as the settings hold it.
    saved: String,
    /// The open project (its key in the settings: its file, else its folder) and its layout as kept.
    project: Option<String>,
    project_saved: String,
    /// The documents worked on last in the open project, newest first, by name; and as written.
    recent: Vec<String>,
    recent_saved: Vec<String>,
    /// The pickers' *Last used* in the open project as written (`form::recent_picks` holds them).
    picks_saved: std::collections::BTreeMap<String, Vec<String>>,
    /// When the dock was looked at last (the window's clock).
    looked: f64,
}

/// Documents kept as worked on last, per project.
const RECENT: usize = 8;

impl Keeper {
    /// The window's: the layouts in the settings now.
    pub fn restored() -> Keeper {
        Keeper { kept: true, saved: editor_core::files::load_settings().layout, ..Default::default() }
    }

    /// The project now open (`None`: none). Returns its kept layout and whether it is its own
    /// (else the editor's, the start for a project without one; `None`: the first one).
    pub fn open_project(&mut self, key: Option<String>) -> Option<(String, bool)> {
        self.project = key;
        let s = if self.kept { Some(editor_core::files::load_settings()) } else { None };
        // (Another project's last used aren't offered in this one.)
        self.picks_saved.clear();
        crate::form::set_recent_picks(Default::default());
        let key = self.project.as_ref()?;
        self.recent = s.as_ref().and_then(|s| s.recent_docs.get(key).cloned()).unwrap_or_default();
        self.recent_saved = self.recent.clone();
        self.picks_saved = s.as_ref().and_then(|s| s.recent_picks.get(key).cloned()).unwrap_or_default();
        crate::form::set_recent_picks(self.picks_saved.clone());
        let own = s.as_ref().and_then(|s| s.layouts.get(key).cloned()).filter(|t| !t.is_empty());
        self.project_saved = own.clone().unwrap_or_default();
        match own {
            Some(text) => Some((text, true)),
            None => self.layout().map(|t| (t, false)),
        }
    }

    /// The editor's layout (`None`: the first one).
    pub fn layout(&self) -> Option<String> {
        (self.kept && !self.saved.is_empty()).then(|| self.saved.clone())
    }

    /// Looks at the layout now and then (not while a button is held: a panel being dragged)
    /// and writes it when it changed: as the project's and as the editor's. Only with a project:
    /// without one there are fewer panels.
    pub fn tick(&mut self, now: f64, dragging: bool, project: Option<String>, text: impl FnOnce() -> String) {
        if !self.kept || project.is_none() || dragging || now - self.looked < 1.0 {
            return;
        }
        // (A project the keeper wasn't told about: its layout is written as it is now.)
        if self.project != project {
            self.project = project;
            self.project_saved.clear();
        }
        self.looked = now;
        let text = text();
        let layout_changed = text != self.project_saved && !text.is_empty();
        let recent_changed = self.recent != self.recent_saved;
        let picks = crate::form::recent_picks();
        let picks_changed = picks != self.picks_saved;
        if !layout_changed && !recent_changed && !picks_changed {
            return;
        }
        let mut s = editor_core::files::load_settings();
        let key = self.project.clone().unwrap_or_default();
        if layout_changed {
            s.layout = text.clone();
            s.layouts.insert(key.clone(), text.clone());
            self.saved = text.clone();
            self.project_saved = text;
        }
        if recent_changed {
            s.recent_docs.insert(key.clone(), self.recent.clone());
            self.recent_saved = self.recent.clone();
        }
        if picks_changed {
            s.recent_picks.insert(key, picks.clone());
            self.picks_saved = picks;
        }
        editor_core::files::save_settings(&s);
    }

    /// A document came to the front: the first of those worked on last.
    pub fn note_document(&mut self, name: String) {
        if self.recent.first() == Some(&name) {
            return;
        }
        self.recent.retain(|n| *n != name);
        self.recent.insert(0, name);
        self.recent.truncate(RECENT);
    }

    /// The documents worked on last in the open project, newest first, by name.
    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    /// Forgets the layout (the project's and the editor's): the first one from now on.
    pub fn forget(&mut self) {
        self.saved.clear();
        self.project_saved.clear();
        if self.kept {
            let mut s = editor_core::files::load_settings();
            s.layout.clear();
            if let Some(key) = &self.project {
                s.layouts.remove(key);
            }
            editor_core::files::save_settings(&s);
        }
    }

    /// The creator's own layouts, by name.
    pub fn own_presets(&self) -> Vec<String> {
        if !self.kept {
            return OWN.with_borrow(|o| o.keys().cloned().collect());
        }
        editor_core::files::load_settings().layout_presets.keys().cloned().collect()
    }

    /// One of the creator's layouts as text.
    pub fn own_preset(&self, name: &str) -> Option<String> {
        if !self.kept {
            return OWN.with_borrow(|o| o.get(name).cloned());
        }
        editor_core::files::load_settings().layout_presets.get(name).cloned()
    }

    /// Keeps `text` as the creator's layout `name` (one of that name is replaced).
    pub fn save_preset(&mut self, name: &str, text: String) {
        if !self.kept {
            OWN.with_borrow_mut(|o| o.insert(name.to_string(), text));
            return;
        }
        let mut s = editor_core::files::load_settings();
        s.layout_presets.insert(name.to_string(), text);
        editor_core::files::save_settings(&s);
    }

    /// Forgets the creator's layout `name`; false when there was none.
    pub fn delete_preset(&mut self, name: &str) -> bool {
        if !self.kept {
            return OWN.with_borrow_mut(|o| o.remove(name).is_some());
        }
        let mut s = editor_core::files::load_settings();
        let had = s.layout_presets.remove(name).is_some();
        editor_core::files::save_settings(&s);
        had
    }
}

thread_local! {
    /// A test's own layouts (a dock that isn't the window's writes nothing into the settings).
    static OWN: std::cell::RefCell<std::collections::BTreeMap<String, String>> = Default::default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::refactor::RefKind;

    /// Documents by name, as the window resolves them (here: any map or item).
    fn resolve(name: &str) -> Option<Tab> {
        match name.split_once(':') {
            Some(("map", m)) => Some(Tab::Map(m.into())),
            Some(("def", rest)) => rest.strip_prefix("item:").map(|id| Tab::Def(RefKind::Item, id.into())),
            _ => (name == "overview").then_some(Tab::Overview),
        }
    }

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
        let text = to_text(&dock, &[], &[]);
        assert!(!text.contains("village") && !text.contains("potion"), "{text}");
        let back = from_text(&text, &resolve).unwrap();
        let tabs: Vec<Tab> = back.dock.iter_all_tabs().map(|(_, t)| t.clone()).collect();
        assert_eq!(tabs.len(), 4, "{tabs:?}");
        let share = |d: &DockState<Tab>| match &d.main_surface()[NodeIndex::root()] {
            egui_dock::Node::Vertical(split) | egui_dock::Node::Horizontal(split) => split.fraction,
            _ => 0.0,
        };
        assert!((share(&back.dock) - 0.35).abs() < 0.001, "the browser's share is kept: {}", share(&back.dock));
        // What isn't a layout is none.
        assert!(from_text("", &resolve).is_none() && from_text("{\"surfaces\":[]}", &resolve).is_none() && from_text("not json", &resolve).is_none());
        // Reset: the first layout with the documents in it.
        let fresh = reset(&dock, true);
        assert!(fresh.find_tab(&Tab::Map("village".into())).is_some() && fresh.find_tab(&Tab::Problems).is_some());
        assert_eq!(to_text(&fresh, &[], &[]), to_text(&first(true), &[], &[]));
        // A layout as 0.36's first builds kept it (the dock alone) is read too.
        let mut old = serde_json::to_value(first(true).map_tabs(|t| kept_name(t, false))).unwrap();
        tidy(&mut old);
        let old = old.to_string();
        assert!(from_text(&old, &resolve).is_some_and(|a| a.dock.find_tab(&Tab::Problems).is_some()));
    }

    /// `panel NAME SHARE`: the divider beside a panel moved by the panel's name, the panel's side of
    /// its split given the share (left or top, right or bottom alike), the same from any layout.
    #[test]
    fn a_panels_share_is_set_by_its_name() {
        let fraction = |d: &DockState<Tab>, tab: &Tab| {
            let (node, _) = d.find_main_surface_tab(tab).unwrap();
            match &d.main_surface()[node.parent().unwrap()] {
                egui_dock::Node::Vertical(split) | egui_dock::Node::Horizontal(split) => (split.fraction, node.is_left()),
                _ => panic!("no split"),
            }
        };
        let mut dock = first(true);
        // Problems below the documents (the right, lower side): the documents keep 0.9.
        assert_eq!(set_share(&mut dock, &Tab::Problems, 0.1), Ok("0.10 of its split".into()));
        let (f, left) = fraction(&dock, &Tab::Problems);
        assert!(!left && (f - 0.9).abs() < 1e-6, "{f}");
        // The browser at the left (the first side): its own share.
        set_share(&mut dock, &Tab::Browser, 0.125).unwrap();
        assert!((fraction(&dock, &Tab::Browser).0 - 0.125).abs() < 1e-6);
        // Whatever ran before: from another layout's shares the same words give the same dock.
        let mut other = first(true);
        set_share(&mut other, &Tab::Browser, 0.4).unwrap();
        set_share(&mut other, &Tab::Overview, 0.3).unwrap();
        let mut again = reset(&other, true);
        set_share(&mut again, &Tab::Problems, 0.1).unwrap();
        set_share(&mut again, &Tab::Browser, 0.125).unwrap();
        assert_eq!(to_text(&again, &[], &[]), to_text(&dock, &[], &[]));
        // Out of range: kept inside; not there, or alone: refused.
        set_share(&mut dock, &Tab::Problems, 2.0).unwrap();
        assert!((fraction(&dock, &Tab::Problems).0 - 0.05).abs() < 1e-6);
        assert!(set_share(&mut dock, &Tab::Help, 0.5).is_err());
        assert!(set_share(&mut DockState::new(vec![Tab::Overview]), &Tab::Overview, 0.5).is_err());
        assert!(set_share(&mut dock, &Tab::Problems, f32::NAN).is_err());
    }

    #[test]
    fn pinned_tabs_and_torn_off_windows_come_back_with_the_layout() {
        let mut dock = first(true);
        let at = dock.find_tab(&Tab::Overview).unwrap();
        dock.set_focused_node_and_surface(at.node_path());
        dock.push_to_focused_leaf(Tab::Map("village".into()));
        dock.push_to_focused_leaf(Tab::Map("cave".into()));
        // A window with an item and the Problems panel, torn off.
        let problems = dock.find_tab(&Tab::Problems).unwrap();
        dock.remove_tab(problems);
        let mut torn = DockState::new(vec![Tab::Def(RefKind::Item, "potion".into()), Tab::Problems]);
        torn.main_surface_mut().split_right(NodeIndex::root(), 0.5, vec![Tab::Def(RefKind::Item, "gone".into())]);
        let rect = egui::Rect::from_min_size(egui::pos2(1600.0, 40.0), egui::vec2(800.0, 600.0));
        let pinned = vec![Tab::Map("village".into())];
        let text = to_text(&dock, &[Window { dock: &torn, rect: Some(rect) }], &pinned);
        // (Only the pinned document of the main window is kept by name.)
        assert!(text.contains("map:village") && !text.contains("map:cave"), "{text}");
        let gone = |name: &str| if name == "def:item:gone" { None } else { resolve(name) };
        let back = from_text(&text, &gone).unwrap();
        assert_eq!(back.pinned, pinned);
        assert!(back.dock.find_tab(&Tab::Map("village".into())).is_some() && back.dock.find_tab(&Tab::Overview).is_some() && back.dock.find_tab(&Tab::Problems).is_none());
        assert_eq!(back.windows.len(), 1);
        let (wdock, wrect) = &back.windows[0];
        let tabs: Vec<Tab> = wdock.iter_all_tabs().map(|(_, t)| t.clone()).collect();
        assert_eq!(tabs, vec![Tab::Def(RefKind::Item, "potion".into()), Tab::Problems], "what is gone is left out");
        assert_eq!(*wrect, Some(rect));
        // The Browser in a window of its own: still a layout.
        let main = DockState::new(vec![Tab::Overview]);
        let browser = DockState::new(vec![Tab::Browser]);
        assert!(from_text(&to_text(&main, &[Window { dock: &browser, rect: None }], &[]), &resolve).is_some());
        assert!(from_text(&to_text(&main, &[], &[]), &resolve).is_none(), "no browser anywhere");
    }

    #[test]
    fn presets_are_arrangements_of_the_same_panels() {
        for (name, _) in PRESETS {
            for project in [true, false] {
                let dock = preset(name, project).unwrap();
                assert!(dock.find_tab(&Tab::Browser).is_some() && dock.find_tab(&Tab::Overview).is_some(), "{name}");
                assert_eq!(dock.find_tab(&Tab::Problems).is_some(), project, "{name}");
                // (Each reads back as a layout.)
                assert!(from_text(&to_text(&dock, &[], &[]), &resolve).is_some(), "{name}");
            }
        }
        assert!(preset("maps", true).is_some() && preset("nothing", true).is_none());
        // The documents open now go into the preset's documents' place.
        let mut dock = first(true);
        dock.push_to_first_leaf(Tab::Map("village".into()));
        let wide = with_documents(preset("Wide", true).unwrap(), &dock);
        let map = wide.find_tab(&Tab::Map("village".into())).unwrap();
        let overview = wide.find_tab(&Tab::Overview).unwrap();
        assert_eq!(map.node_path(), overview.node_path());
    }
}
