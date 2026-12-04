//! The World view: every map as a card with its picture, the ways between them (portals,
//! transitions, edges) as arrows, and what is wrong with them said on the spot: a map nothing
//! leads to, a way that leads nowhere. A click opens a map; cards can be dragged about, and
//! lie where they were left the next time (noted with the creator's folders and tags); a card
//! let go on another is pushed to the nearest free place. A click on a way selects it and says
//! which it is; a double click opens its map at its zone.

use std::collections::HashMap;

use eframe::egui;
use editor_core::search::Target;
use editor_core::world::{Link, Way, WorldMap};
use editor_core::Workspace;

/// Points of a card per tile: a card's longer side is about 220 points, whatever the map's
/// size (a room isn't a dot beside the wilderness).
fn scale_of(m: &WorldMap) -> f32 {
    (220.0 / m.width.max(m.height).max(1) as f32).min(7.0)
}

/// Room between the cards of a column (the view's own points): a card's name above it, its
/// size below the one above.
const GAP: f32 = 56.0;

/// `text` laid out on one line, cut with "…" to `width`.
fn cut(painter: &egui::Painter, text: String, font: egui::FontId, color: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    painter.layout_job(job)
}

#[derive(Default)]
pub struct WorldView {
    maps: Vec<WorldMap>,
    textures: HashMap<String, egui::TextureHandle>,
    /// Where each card's picture has its top-left corner (the view's own points).
    pos: HashMap<String, egui::Pos2>,
    /// What the survey was made of: made again when it changes.
    key: String,
    /// The view's shift and zoom.
    pan: egui::Vec2,
    zoom: f32,
    /// The way picked by a click: its map and its place among that map's ways.
    picked: Option<(String, usize)>,
}

/// Room kept around a card when one is let go near it (its name above, its size below).
const CLEAR: f32 = 24.0;

/// A way in a creator's words: "Transition gate on village, to forest_gate on forest".
fn way_words(map: &str, l: &Link) -> String {
    let what = match l.way {
        Way::Portal => format!("Portal {}", l.zone),
        Way::Transition => format!("Transition {}", l.zone),
        Way::Edge => "The edge".to_string(),
        Way::Travel => format!("World exit {}", l.zone),
    };
    let to = match (l.to_map.is_empty(), l.to_zone.is_empty()) {
        (true, _) => "leading nowhere yet".to_string(),
        (false, true) => format!("to {}", l.to_map),
        (false, false) => format!("to {} on {}", l.to_zone, l.to_map),
    };
    let problem = if l.problem.is_empty() { String::new() } else { format!(" ({})", l.problem) };
    format!("{what} on {map}, {to}{problem}")
}

/// How far `p` is from the segment `a`..`b`.
fn distance_to(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t).distance(p)
}

fn way_color(way: Way) -> egui::Color32 {
    // (On a light background: the same hues, darker.)
    if !crate::prefs::dark() {
        return match way {
            Way::Portal => egui::Color32::from_rgb(140, 60, 210),
            Way::Transition => egui::Color32::from_rgb(200, 110, 0),
            Way::Edge => egui::Color32::from_rgb(30, 140, 50),
            Way::Travel => egui::Color32::from_rgb(170, 40, 40),
        };
    }
    match way {
        Way::Portal => egui::Color32::from_rgb(200, 120, 255),
        Way::Transition => egui::Color32::from_rgb(255, 160, 60),
        Way::Edge => egui::Color32::from_rgb(110, 220, 130),
        Way::Travel => egui::Color32::from_rgb(240, 110, 100),
    }
}

impl WorldView {
    /// `maps=N unreached=[…] problems=N` for the script's `status`.
    pub fn status(&self) -> String {
        let unreached: Vec<&str> = self.maps.iter().filter(|m| !m.reached).map(|m| m.name.as_str()).collect();
        let (links, problems) = self.maps.iter().flat_map(|m| &m.links).fold((0, 0), |(l, p), link| (l + 1, p + usize::from(!link.problem.is_empty())));
        let picked = self.picked.as_ref().and_then(|(m, k)| Some(format!("{m}:{}", self.maps.iter().find(|x| x.name == *m)?.links.get(*k)?.zone))).unwrap_or("-".into());
        let cards: Vec<String> = self.maps.iter().filter_map(|m| self.pos.get(&m.name).map(|p| format!("{}@{:.0},{:.0}", m.name, p.x, p.y))).collect();
        format!("maps={} links={links} unreached=[{}] problems={problems} picked={picked} cards=[{}]", self.maps.len(), unreached.join(","), cards.join(" "))
    }

    /// A card's place and size (the view's own points, as `pos` has them).
    fn card_rect(&self, m: &WorldMap) -> Option<egui::Rect> {
        Some(egui::Rect::from_min_size(*self.pos.get(&m.name)?, egui::vec2(m.width as f32, m.height as f32) * scale_of(m)))
    }

    /// Card `name` let go where it lies over another (with the room for their names): pushed to
    /// the nearest place where it lies over none.
    fn make_room(&mut self, name: &str) {
        let Some(me) = self.maps.iter().find(|m| m.name == name) else { return };
        let Some(mine) = self.card_rect(me) else { return };
        let others: Vec<egui::Rect> = self.maps.iter().filter(|m| m.name != name).filter_map(|m| self.card_rect(m)).map(|r| r.expand(CLEAR)).collect();
        let free = |r: egui::Rect| others.iter().all(|o| !o.intersects(r));
        if free(mine) {
            return;
        }
        for step in 1..=200 {
            let d = step as f32 * 12.0;
            for k in 0..16 {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                let r = mine.translate(egui::vec2(a.cos(), a.sin()) * d);
                if free(r) {
                    self.pos.insert(name.to_string(), r.min);
                    return;
                }
            }
        }
    }

    /// Looks at the project again when it changed since the last look.
    fn refresh(&mut self, ctx: &egui::Context, ws: &Workspace) {
        let key = format!("{}|{}|{}", ws.maps.join(","), ws.timeline.status(), ws.is_dirty());
        if key == self.key && !self.maps.is_empty() {
            return;
        }
        self.key = key;
        self.maps = ws.survey_world();
        self.textures.clear();
        for m in &self.maps {
            if m.picture.len() == (m.width * m.height * 4) as usize {
                let image = egui::ColorImage::from_rgba_unmultiplied([m.width as usize, m.height as usize], &m.picture);
                self.textures.insert(m.name.clone(), ctx.load_texture(format!("world {}", m.name), image, egui::TextureOptions::NEAREST));
            }
        }
        // Cards that have no place yet: a column for each step from the start map, the maps
        // nothing leads to last. Where the creator left a card, it lies.
        self.pos.retain(|name, _| self.maps.iter().any(|m| m.name == *name));
        for (name, meta) in ws.meta.of_kind(rustpg2d_engine::refactor::RefKind::Map) {
            if let Some([x, y]) = meta.card {
                self.pos.insert(name.to_string(), egui::pos2(x, y));
            }
        }
        let mut columns: std::collections::BTreeMap<u32, Vec<&WorldMap>> = std::collections::BTreeMap::new();
        for m in &self.maps {
            columns.entry(m.distance.unwrap_or(u32::MAX)).or_default().push(m);
        }
        let mut x = 30.0;
        for (_, column) in columns {
            let mut y = 40.0;
            let mut widest: f32 = 0.0;
            for m in column {
                let size = egui::vec2(m.width as f32, m.height as f32) * scale_of(m);
                self.pos.entry(m.name.clone()).or_insert(egui::pos2(x, y));
                y += size.y + GAP;
                widest = widest.max(size.x);
            }
            x += widest.max(120.0) + 110.0;
        }
    }

    /// The tab. Returns where a click asked to go: a map (a card), a map at a way's zone (a
    /// double click on the way).
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) -> Option<Target> {
        if self.zoom == 0.0 {
            self.zoom = 1.0;
        }
        self.refresh(ui.ctx(), ws);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("The world").strong());
            let unreached = self.maps.iter().filter(|m| !m.reached).count();
            let problems = self.maps.iter().flat_map(|m| &m.links).filter(|l| !l.problem.is_empty()).count();
            ui.weak(crate::shell::count_of(self.maps.len(), "Map"));
            if unreached > 0 {
                ui.colored_label(ui.visuals().warn_fg_color, format!("{unreached} nothing leads to"));
            }
            if problems > 0 {
                ui.colored_label(ui.visuals().error_fg_color, format!("{} that {} nowhere", editor_core::words::count_of(problems, "way"), if problems == 1 { "leads" } else { "lead" }));
            }
            ui.separator();
            for (way, label) in [(Way::Portal, "portal"), (Way::Transition, "transition"), (Way::Edge, "edge"), (Way::Travel, "world exit")] {
                ui.colored_label(way_color(way), label);
            }
            ui.separator();
            if ui.button("Tidy").on_hover_text("Puts every card back in its column: by how many maps lie between it and the start").clicked() {
                for name in self.pos.keys().cloned().collect::<Vec<_>>() {
                    ws.set_card_place(&name, None);
                }
                self.pos.clear();
                self.key.clear();
            }
            ui.weak("Click a map to open it, a way to see which it is (a double click opens it on its map). Drag a card to move it, the background to move the view; the wheel zooms.");
        });
        // A world of one map: how it becomes more.
        if self.maps.len() <= 1 {
            ui.horizontal_wrapped(|ui| {
                ui.weak("This game is one map so far. Make another (+ New map in the Project browser, or Ctrl+N), then draw a transition zone at an edge of one (the Zones tool): the editor asks where on the other map it leads, and the way shows here as a line.");
            });
        }
        ui.separator();
        let rect = ui.available_rect_before_wrap();
        let back = ui.interact(rect, egui::Id::unique("world view"), egui::Sense::click_and_drag());
        if back.dragged() {
            self.pan += back.drag_delta();
        }
        if back.contains_pointer() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom = (self.zoom * 1.1f32.powf((scroll / 50.0).clamp(-3.0, 3.0))).clamp(0.25, 4.0);
            }
        }
        let painter = ui.painter_at(rect);
        let (pan, zoom) = (self.pan, self.zoom);
        let at = |p: egui::Pos2| rect.min + pan + p.to_vec2() * zoom;
        let start = ws.project.config.start_map.clone();
        let start = &start;
        let mut open = None;
        let mut dropped: Option<String> = None;
        let font = egui::FontId::proportional(13.0);

        // The cards.
        let mut moved: Option<(String, egui::Vec2)> = None;
        for m in &self.maps {
            let Some(pos) = self.pos.get(&m.name).copied() else { continue };
            let size = egui::vec2(m.width as f32, m.height as f32) * scale_of(m) * zoom;
            let card = egui::Rect::from_min_size(at(pos), size);
            let r = ui.interact(card.expand(3.0), egui::Id::unique(("world card", &m.name)), egui::Sense::click_and_drag());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, m.name.clone()));
            if r.clicked() {
                open = Some(Target::Map(m.name.clone()));
            }
            if r.dragged() {
                moved = Some((m.name.clone(), r.drag_delta() / zoom));
            }
            if r.drag_stopped() {
                dropped = Some(m.name.clone());
            }
            let problems: Vec<String> = m.links.iter().filter(|l| !l.problem.is_empty()).map(|l| format!("{}: {}", if l.zone.is_empty() { "An edge" } else { &l.zone }, l.problem)).collect();
            let frame = if !problems.is_empty() {
                ui.visuals().error_fg_color
            } else if !m.reached {
                ui.visuals().warn_fg_color
            } else if r.hovered() {
                ui.visuals().strong_text_color()
            } else {
                egui::Color32::from_gray(110)
            };
            painter.rect_filled(card.expand(3.0), 3.0, egui::Color32::from_gray(24));
            if let Some(t) = self.textures.get(&m.name) {
                painter.image(t.id(), card, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            painter.rect_stroke(card.expand(3.0), 3.0, egui::Stroke::new(if r.hovered() { 2.0 } else { 1.0 }, frame), egui::StrokeKind::Outside);
            let mut title = m.name.clone();
            if m.name == *start {
                title += "  (the game starts here)";
            }
            // The labels keep their size while the cards shrink: each is cut to its card's
            // width, and the size below is left out when the gap to the next card is too small
            // for it and that card's name (the cards of a column lie GAP apart).
            let room = (card.width() + 4.0).max(36.0);
            // (The labels lie on the canvas: the theme's colour for strong text.)
            let ink = ui.visuals().strong_text_color();
            let name = cut(&painter, title.clone(), font.clone(), ink, room);
            // (A name cut short is there in full under the pointer.)
            let r = if name.elided { r.on_hover_text(title) } else { r };
            painter.galley(card.left_top() - egui::vec2(2.0, 6.0 + name.size().y), name, ink);
            let small = egui::FontId::proportional(11.0);
            if GAP * zoom >= 12.0 + font.size + small.size + 6.0 {
                let mut note = format!("{} x {}", m.width, m.height);
                if !m.reached {
                    note += " · nothing leads here";
                }
                let color = if m.reached { ui.visuals().weak_text_color() } else { ui.visuals().warn_fg_color };
                let note = cut(&painter, note, small, color, room);
                painter.galley(card.left_bottom() + egui::vec2(-2.0, 6.0), note, color);
            }
            if !problems.is_empty() {
                r.on_hover_text(problems.join("\n"));
            } else if !m.reached {
                r.on_hover_text("No portal, transition or edge of another map leads here.");
            }
        }
        if let Some((name, d)) = moved {
            if let Some(p) = self.pos.get_mut(&name) {
                *p += d;
            }
        }
        // A card let go lies there from now on (pushed off any it was let go on).
        if let Some(name) = dropped {
            self.make_room(&name);
            if let Some(p) = self.pos.get(&name).copied() {
                ws.set_card_place(&name, Some([p.x.round(), p.y.round()]));
            }
        }

        // The ways: from where each starts on its map to where it arrives on the other.
        let mut ways: Vec<(usize, usize, egui::Pos2, egui::Pos2)> = Vec::new();
        for (i, m) in self.maps.iter().enumerate() {
            let Some(from_card) = self.pos.get(&m.name).copied() else { continue };
            for (k, l) in m.links.iter().enumerate() {
                let a = at(from_card + egui::vec2(l.from.0, l.from.1) * scale_of(m));
                let color = if l.problem.is_empty() { way_color(l.way) } else { ui.visuals().error_fg_color };
                let b = match (self.pos.get(&l.to_map), self.maps.iter().find(|x| x.name == l.to_map)) {
                    (Some(to_card), Some(other)) => {
                        let (tx, ty) = l.to.unwrap_or((other.width as f32 / 2.0, other.height as f32 / 2.0));
                        at(*to_card + egui::vec2(tx, ty) * scale_of(other))
                    }
                    // A way that leads nowhere: a stub with a cross.
                    _ => {
                        let b = a + egui::vec2(26.0, -18.0);
                        painter.line_segment([b + egui::vec2(-4.0, -4.0), b + egui::vec2(4.0, 4.0)], egui::Stroke::new(2.0, color));
                        painter.line_segment([b + egui::vec2(-4.0, 4.0), b + egui::vec2(4.0, -4.0)], egui::Stroke::new(2.0, color));
                        b
                    }
                };
                let picked = self.picked.as_ref().is_some_and(|(pm, pk)| *pm == m.name && *pk == k);
                if picked {
                    painter.line_segment([a, b], egui::Stroke::new(6.0, ui.visuals().selection.bg_fill));
                }
                painter.line_segment([a, b], egui::Stroke::new(if picked { 3.0 } else { 1.5 }, color.gamma_multiply(0.85)));
                painter.circle_filled(a, 3.0, color);
                ways.push((i, k, a, b));
                // The head, a little before the end.
                let dir = (b - a).normalized();
                if dir.is_finite() && (b - a).length() > 24.0 {
                    let (tip, n) = (b - dir * 4.0, egui::vec2(-dir.y, dir.x));
                    painter.add(egui::Shape::convex_polygon(vec![tip, tip - dir * 9.0 + n * 4.5, tip - dir * 9.0 - n * 4.5], color, egui::Stroke::NONE));
                }
            }
        }
        // A click on a way picks it and says which it is; a double click opens its map at its
        // zone (a click beside every way lets go of it).
        if back.clicked() || back.double_clicked() {
            let near = back.interact_pointer_pos().and_then(|p| ways.iter().map(|(i, k, a, b)| (distance_to(p, *a, *b), *i, *k)).filter(|(d, _, _)| *d <= 6.0).min_by(|x, y| x.0.total_cmp(&y.0)));
            match near {
                Some((_, i, k)) => {
                    let m = &self.maps[i];
                    let l = &m.links[k];
                    ws.set_status(way_words(&m.name, l));
                    if back.double_clicked() {
                        open = Some(if l.zone_uid == 0 { Target::Map(m.name.clone()) } else { Target::Zone(m.name.clone(), l.zone_uid) });
                    }
                    self.picked = Some((m.name.clone(), k));
                }
                None => self.picked = None,
            }
        }
        open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(name: &str) -> WorldMap {
        WorldMap { name: name.into(), width: 20, height: 20, picture: Vec::new(), links: Vec::new(), reached: true, distance: Some(0) }
    }

    #[test]
    fn a_card_let_go_on_another_is_pushed_to_the_nearest_free_place() {
        let mut view = WorldView { maps: vec![map("a"), map("b"), map("c")], ..Default::default() };
        view.pos.insert("a".into(), egui::pos2(0.0, 0.0));
        view.pos.insert("c".into(), egui::pos2(600.0, 0.0));
        // b let go half over a: it moves off a (and its names' room), not far.
        view.pos.insert("b".into(), egui::pos2(60.0, 40.0));
        view.make_room("b");
        let (a, b, c) = (view.card_rect(&view.maps[0]).unwrap(), view.card_rect(&view.maps[1]).unwrap(), view.card_rect(&view.maps[2]).unwrap());
        assert!(!a.expand(CLEAR).intersects(b) && !c.expand(CLEAR).intersects(b), "{b:?}");
        assert!(b.min.distance(egui::pos2(60.0, 40.0)) < 260.0, "pushed only as far as needed: {b:?}");
        // A card let go where it is free stays.
        view.pos.insert("c".into(), egui::pos2(900.0, 500.0));
        view.make_room("c");
        assert_eq!(view.pos["c"], egui::pos2(900.0, 500.0));
    }

    #[test]
    fn a_way_is_found_near_its_line_and_said_in_words() {
        assert_eq!(distance_to(egui::pos2(5.0, 3.0), egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0)), 3.0);
        assert_eq!(distance_to(egui::pos2(-4.0, 3.0), egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0)), 5.0, "past its end: from the end");
        let l = Link { way: Way::Transition, zone: "east_road".into(), zone_uid: 7, from: (1.0, 1.0), to_map: "forest".into(), to_zone: "west_road".into(), to: Some((2.0, 2.0)), problem: String::new() };
        assert_eq!(way_words("village", &l), "Transition east_road on village, to west_road on forest");
    }
}
