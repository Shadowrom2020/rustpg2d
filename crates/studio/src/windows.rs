//! Tabs torn off into windows of their own (a map on one screen, an item on the other): each is
//! an egui viewport (a real window of the system, drawn by the same wgpu device, so the map's
//! canvas and the Play tab draw there as in the main window) holding a dock of its own.
//!
//! A tab becomes a window when it is dragged out to where no group takes it (out of the window,
//! or onto a place in it without a group), or with *Move to a new window* in its menu: egui_dock
//! makes one of its floating windows inside the main window for it, and the shell turns that into
//! a window of the system at once (`Windows::take_floating`), where it was dropped. A window's
//! tabs go back with *Back into the main window* in a tab's menu, or all of them when it is
//! closed. egui_dock's drag and drop works inside one dock, and each window has its own
//! (egui_dock 0.23 has no windows of the system): a tab dragged out of its window and let go
//! over another goes into the group under the pointer there (`put_at`, from the shell's
//! `dropped_tab`). An asset dragged from the Project browser or the Library tab and let go over
//! another window is handed to it (`dragref::carry`): the system gives the release to the window
//! the drag began in, so that window passes it on.
//!
//! The windows are part of the layout (`layout.rs`): where they stand and what they show come
//! back with the project.

use eframe::egui;
use egui_dock::{DockState, NodeIndex, Surface};

use crate::shell::Tab;

/// A window torn off.
pub struct Torn {
    /// Its number (the viewport's id is made from it; scripts name windows by it).
    pub id: u64,
    pub dock: DockState<Tab>,
    /// Where it was put when it was made (its outer corner on the screen) and its size, in
    /// points: what the window was made with (the system moves it from there).
    start: (Option<egui::Pos2>, egui::Vec2),
    /// Where it is now, as it was seen last: its outer corner on the screen and the size of its
    /// inside (what a window is made with again).
    pub at: Option<egui::Rect>,
    /// Where its inside begins on the screen (to place a window torn off from it).
    pub inner: Option<egui::Pos2>,
    /// Its close button was pressed: its tabs go back into the main window.
    pub closing: bool,
}

impl Torn {
    pub fn viewport(&self) -> egui::ViewportId {
        egui::ViewportId::from_hash_of(("torn off", self.id))
    }

    /// The window as the system makes it: titled after its tab in front.
    pub fn builder(&mut self, title: &str) -> egui::ViewportBuilder {
        let (pos, size) = self.start;
        let mut b = egui::ViewportBuilder::default().with_title(format!("{title} - R(ust)PG2D Studio")).with_inner_size(size).with_min_inner_size([320.0, 240.0]);
        if let Some(p) = pos {
            b = b.with_position(p);
        }
        b
    }

    /// The tab in front of the window (its focused group's, else its first group's).
    pub fn front(&mut self) -> Option<Tab> {
        if let Some((_, t)) = self.dock.find_active_focused() {
            return Some(t.clone());
        }
        self.dock.iter_leaves().next().and_then(|(_, leaf)| leaf.tabs().get(leaf.active.0).cloned())
    }

    /// Its tabs' names, for `status`.
    fn names(&self) -> Vec<String> {
        self.dock.iter_all_tabs().map(|(_, t)| t.name()).collect()
    }

    /// Notes where the window is and whether its close button was pressed (in its own pass).
    pub fn note(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let v = i.viewport();
            if v.close_requested() {
                self.closing = true;
            }
            if let (Some(outer), Some(inner)) = (v.outer_rect, v.inner_rect) {
                self.at = Some(egui::Rect::from_min_size(outer.min, inner.size()));
            }
            if let Some(r) = v.inner_rect {
                self.inner = Some(r.min);
            }
        });
    }
}

/// The windows torn off, and which one is worked in.
#[derive(Default)]
pub struct Windows {
    pub list: Vec<Torn>,
    next: u64,
    /// The window worked in last (its tab in front is the one commands and script words take);
    /// `None`: the main window.
    pub front: Option<u64>,
    /// A window to bring forward with the next frame (a tab of it was shown).
    pub raise: Option<u64>,
}

impl Windows {
    /// A new window holding `dock`: at `pos` on the screen (its outer corner; `None`: where the
    /// system puts it), `size` large.
    pub fn open(&mut self, dock: DockState<Tab>, pos: Option<egui::Pos2>, size: egui::Vec2) -> u64 {
        self.next += 1;
        let size = egui::vec2(size.x.max(320.0), size.y.max(240.0));
        self.list.push(Torn { id: self.next, dock, start: (pos, size), at: pos.map(|p| egui::Rect::from_min_size(p, size)), inner: None, closing: false });
        self.next
    }

    /// The window that holds `tab`, by its place in the list.
    pub fn find(&self, tab: &Tab) -> Option<usize> {
        self.list.iter().position(|w| w.dock.find_tab(tab).is_some())
    }

    pub fn by_id(&mut self, id: u64) -> Option<&mut Torn> {
        self.list.iter_mut().find(|w| w.id == id)
    }

    /// Every tab in the windows.
    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.list.iter().flat_map(|w| w.dock.iter_all_tabs().map(|(_, t)| t))
    }

    /// Every floating window egui_dock made in `dock` (a tab dragged out, or *Move to a new
    /// window*) becomes a window of the system: at the pointer (`pointer`: on the screen, where
    /// the tab was let go), as large as `size` (the group it came from, when known).
    pub fn take_floating(&mut self, dock: &mut DockState<Tab>, pointer: Option<egui::Pos2>, size: impl Fn(&Tab) -> Option<egui::Vec2>) -> Vec<u64> {
        let floating: Vec<egui_dock::SurfaceIndex> = dock.iter_surfaces_indexed().filter(|(_, s)| matches!(s, Surface::Window(..))).map(|(i, _)| i).collect();
        let mut made = Vec::new();
        for index in floating {
            if let Some(Surface::Window(tree, _)) = dock.remove_surface(index) {
                let mut own = DockState::new(Vec::new());
                *own.main_surface_mut() = tree;
                let first = own.iter_all_tabs().next().map(|(_, t)| t.clone());
                if first.is_none() {
                    continue;
                }
                let size = first.as_ref().and_then(&size).map_or(egui::vec2(900.0, 650.0), |s| s * 0.9);
                // (The window's title bar under the pointer, as a tab dropped there would be.)
                let pos = pointer.map(|p| p - egui::vec2(40.0, 12.0));
                made.push(self.open(own, pos, size));
            }
        }
        made
    }

    /// Takes the windows' tabs out that were closed, and the windows left empty; returns the
    /// windows closed with the tabs they still held (they go back into the main window).
    pub fn closed(&mut self) -> Vec<Vec<Tab>> {
        let mut back = Vec::new();
        self.list.retain_mut(|w| {
            let empty = w.dock.iter_all_tabs().next().is_none();
            if w.closing || empty {
                back.push(w.dock.iter_all_tabs().map(|(_, t)| t.clone()).collect());
                return false;
            }
            true
        });
        if self.front.is_some_and(|f| !self.list.iter().any(|w| w.id == f)) {
            self.front = None;
        }
        back
    }

    /// `windows=` of `status`: `[1:map:village,play 2:def:item:potion]` (`[]`: none).
    pub fn status(&self) -> String {
        let list: Vec<String> = self.list.iter().map(|w| format!("{}:{}", w.id, w.names().join(","))).collect();
        format!("[{}]", list.join(" "))
    }
}

/// Takes `tab` out of `dock` (`None`: it isn't there).
pub fn take(dock: &mut DockState<Tab>, tab: &Tab) -> Option<Tab> {
    let at = dock.find_tab(tab)?;
    dock.remove_tab(at)
}

/// Puts a tab back into the main window, in its place: the browser at the left, Problems and
/// History below (beside each other), a document where the documents are.
pub fn put_back(dock: &mut DockState<Tab>, tab: Tab) {
    if dock.find_tab(&tab).is_some() {
        return;
    }
    if dock.iter_all_tabs().next().is_none() {
        *dock = DockState::new(vec![tab]);
        return;
    }
    match tab {
        Tab::Browser => {
            dock.main_surface_mut().split_left(NodeIndex::root(), 0.2, vec![tab]);
        }
        Tab::Problems | Tab::History | Tab::Log => match dock.find_tab_from(|t| matches!(t, Tab::Problems | Tab::History | Tab::Log)) {
            Some(at) => {
                dock.set_focused_node_and_surface(at.node_path());
                dock.push_to_focused_leaf(tab);
            }
            None => {
                let docs = dock.find_tab_from(|t| !matches!(t, Tab::Browser));
                let node = docs.map_or(NodeIndex::root(), |at| at.node);
                dock.main_surface_mut().split_below(node, 0.72, vec![tab]);
            }
        },
        _ => {
            // (Where the Overview is, else beside another document.)
            match dock.find_tab(&Tab::Overview).or_else(|| dock.find_tab_from(|t| !matches!(t, Tab::Browser | Tab::Problems | Tab::History | Tab::Log))) {
                Some(at) => dock.set_focused_node_and_surface(at.node_path()),
                None => {
                    let first = dock.iter_leaves().next().map(|(p, _)| p);
                    if let Some(path) = first {
                        dock.set_focused_node_and_surface(path);
                    }
                }
            }
            dock.push_to_focused_leaf(tab);
        }
    }
}

/// Puts `tab` into the group of `dock` that lies at `at` (in its window's points, where the
/// groups were drawn last), in front: a tab dragged from another window and let go on a group.
/// Gives the tab back when no group is there.
pub fn put_at(dock: &mut DockState<Tab>, tab: Tab, at: egui::Pos2) -> Result<(), Tab> {
    if dock.find_tab(&tab).is_some() {
        return Ok(());
    }
    let Some(path) = dock.iter_leaves().find(|(_, l)| l.rect.contains(at)).map(|(p, _)| p) else { return Err(tab) };
    dock.set_focused_node_and_surface(path);
    dock.push_to_focused_leaf(tab);
    Ok(())
}

/// [`put_at`], else where [`put_back`] puts it.
pub fn put_at_or_back(dock: &mut DockState<Tab>, tab: Tab, at: Option<egui::Pos2>) {
    let tab = match at {
        Some(at) => match put_at(dock, tab, at) {
            Ok(()) => return,
            Err(t) => t,
        },
        None => tab,
    };
    put_back(dock, tab);
}

/// Keeps the pinned tabs of every group at its left, in the order they were pinned; the tab in
/// front stays in front.
pub fn pinned_left(dock: &mut DockState<Tab>, pinned: &[Tab]) {
    if pinned.is_empty() {
        return;
    }
    for (_, leaf) in dock.iter_leaves_mut() {
        let rank = |t: &Tab| pinned.iter().position(|p| p == t).unwrap_or(usize::MAX);
        if leaf.tabs.windows(2).all(|w| rank(&w[0]) <= rank(&w[1])) {
            continue;
        }
        let front = leaf.tabs.get(leaf.active.0).cloned();
        leaf.tabs.sort_by_key(|t| rank(t));
        if let Some(k) = front.and_then(|f| leaf.tabs.iter().position(|t| *t == f)) {
            leaf.active = egui_dock::TabIndex(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::refactor::RefKind;

    #[test]
    fn a_floating_window_becomes_a_window_of_its_own_and_comes_back_when_closed() {
        let mut dock = crate::layout::first(true);
        dock.push_to_first_leaf(Tab::Map("village".into()));
        dock.push_to_first_leaf(Tab::Def(RefKind::Item, "potion".into()));
        // (As egui_dock does when a tab is dragged out, or *Move to a new window*.)
        let at = dock.find_tab(&Tab::Map("village".into())).unwrap();
        dock.detach_tab(at, egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(600.0, 400.0)));
        let mut windows = Windows::default();
        let made = windows.take_floating(&mut dock, Some(egui::pos2(2000.0, 300.0)), |_| Some(egui::vec2(1000.0, 700.0)));
        assert_eq!(made, vec![1]);
        assert!(dock.find_tab(&Tab::Map("village".into())).is_none() && dock.iter_surfaces().count() == 1, "out of the main window");
        assert_eq!(windows.status(), "[1:map:village]");
        assert_eq!(windows.find(&Tab::Map("village".into())), Some(0));
        let w = &mut windows.list[0];
        assert_eq!(w.at.map(|r| (r.min, r.size())), Some((egui::pos2(1960.0, 288.0), egui::vec2(900.0, 630.0))));
        assert_eq!(w.front(), Some(Tab::Map("village".into())));
        // Closed: its tabs go back, a document where the documents are.
        w.closing = true;
        let back = windows.closed();
        assert_eq!(back, vec![vec![Tab::Map("village".into())]]);
        for tab in back.into_iter().flatten() {
            put_back(&mut dock, tab);
        }
        let map = dock.find_tab(&Tab::Map("village".into())).unwrap();
        assert_eq!(map.node_path(), dock.find_tab(&Tab::Overview).unwrap().node_path());
        assert_eq!(windows.status(), "[]");
        // Panels go back to their places.
        let problems = take(&mut dock, &Tab::Problems).unwrap();
        let history = take(&mut dock, &Tab::History).unwrap();
        put_back(&mut dock, problems);
        put_back(&mut dock, history);
        assert_eq!(dock.find_tab(&Tab::Problems).unwrap().node_path(), dock.find_tab(&Tab::History).unwrap().node_path());
        let browser = take(&mut dock, &Tab::Browser).unwrap();
        put_back(&mut dock, browser);
        assert!(dock.find_tab(&Tab::Browser).is_some());
    }

    /// A tab let go on a group of another window goes into that group, in front.
    #[test]
    fn a_tab_put_where_it_was_let_go_joins_the_group_there() {
        struct Plain;
        impl egui_dock::TabViewer for Plain {
            type Tab = Tab;
            fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
                tab.name().into()
            }
            fn ui(&mut self, _ui: &mut egui::Ui, _tab: &mut Tab) {}
            fn id(&mut self, tab: &mut Tab) -> egui::Id {
                egui::Id::unique(tab.name())
            }
        }
        let mut dock = DockState::new(vec![Tab::Overview]);
        dock.main_surface_mut().split_right(NodeIndex::root(), 0.5, vec![Tab::World]);
        // (Drawn once: the groups know where they are.)
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 400.0)).with_accessibility_check(false).build_ui_state(
            |ui, dock: &mut DockState<Tab>| {
                egui_dock::DockArea::new(dock).show_inside(ui, &mut Plain);
            },
            dock,
        );
        h.run();
        let mut dock = std::mem::replace(h.state_mut(), DockState::new(Vec::new()));
        let right = dock.iter_leaves().find(|(_, l)| l.tabs().contains(&Tab::World)).map(|(_, l)| l.rect).unwrap();
        put_at(&mut dock, Tab::Names, right.center()).unwrap();
        let (_, leaf) = dock.iter_leaves().find(|(_, l)| l.tabs().contains(&Tab::Names)).unwrap();
        assert!(leaf.tabs().contains(&Tab::World), "beside the World view, where it was let go");
        assert_eq!(leaf.tabs()[leaf.active.0], Tab::Names, "in front");
        // Nowhere a group is: given back, and put where such a tab goes.
        let back = put_at(&mut dock, Tab::Help, egui::pos2(-50.0, -50.0)).unwrap_err();
        put_at_or_back(&mut dock, back, None);
        assert_eq!(dock.find_tab(&Tab::Help).unwrap().node_path(), dock.find_tab(&Tab::Overview).unwrap().node_path());
    }

    #[test]
    fn pinned_tabs_stand_at_the_left_of_their_group() {
        let mut dock = DockState::new(vec![Tab::Overview, Tab::World, Tab::Map("village".into()), Tab::Names]);
        let pinned = vec![Tab::Names, Tab::Map("village".into())];
        // (The World view in front.)
        let world = dock.find_tab(&Tab::World).unwrap();
        dock.set_active_tab(world).unwrap();
        pinned_left(&mut dock, &pinned);
        let tabs: Vec<Tab> = dock.iter_all_tabs().map(|(_, t)| t.clone()).collect();
        assert_eq!(tabs, vec![Tab::Names, Tab::Map("village".into()), Tab::Overview, Tab::World]);
        let (_, leaf) = dock.iter_leaves().next().unwrap();
        assert_eq!(leaf.tabs()[leaf.active.0], Tab::World, "the tab in front stays in front");
    }
}
