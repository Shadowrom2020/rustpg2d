//! What the editor's Play tab can have drawn over the running game to see what it goes by: its zones and events, what
//! stops whom, the spots props are used from, the ways characters walk, how far creatures notice the party. Each is a
//! switch of its own ([`Overlays`]), all off until the editor sets them ([`Game::set_overlays`]): the game played by
//! itself has none. (F3 shows the collision, zones and hitboxes in any development run: [`Game::draw_debug`].)

use super::stealth::NEAR_NOTICE;
use super::text::{draw_plain, measure_plain, role, Role};
use super::*;
use crate::defs::Behavior;
use crate::events::TriggerOn;

/// What is drawn over the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlays {
    /// Zones with their names and events, placed things with events of their own, the map's events.
    pub zones: bool,
    /// What stops walking and shots: tiles, scenery, the hitboxes of everything placed.
    pub hitboxes: bool,
    /// Where a seat, a bed or a workplace is used from, and the way its user faces.
    pub spots: bool,
    /// The ways characters are walking now.
    pub paths: bool,
    /// How far hunting creatures notice the party.
    pub senses: bool,
}

impl Overlays {
    /// Their names for a script, in the order of the Play tab's switches.
    pub const NAMES: [&'static str; 5] = ["zones", "hitboxes", "spots", "paths", "senses"];

    pub fn get(&self, name: &str) -> Option<bool> {
        Some(match name {
            "zones" => self.zones,
            "hitboxes" => self.hitboxes,
            "spots" => self.spots,
            "paths" => self.paths,
            "senses" => self.senses,
            _ => return None,
        })
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "zones" => &mut self.zones,
            "hitboxes" => &mut self.hitboxes,
            "spots" => &mut self.spots,
            "paths" => &mut self.paths,
            "senses" => &mut self.senses,
            _ => return None,
        })
    }

    pub fn any(&self) -> bool {
        *self != Overlays::default()
    }
}

/// Lines on the ground, in world pixels.
const LINE: f32 = 1.5;
const ZONE: Color = SKYBLUE;
const EVENT: Color = Color::new(1.0, 0.8, 0.25, 1.0);
const SPOT: Color = Color::new(0.45, 1.0, 0.55, 1.0);
const WAY: Color = Color::new(0.35, 0.9, 1.0, 0.95);
const HUNT: Color = Color::new(1.0, 0.35, 0.3, 1.0);
const SENSE: Color = Color::new(0.85, 0.55, 1.0, 0.9);

fn faded(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

/// What an event waits for, short: `Enter`, `Custom event gate`.
fn waits_for(on: &TriggerOn) -> String {
    match on {
        TriggerOn::Custom { name } => format!("{} {name}", on.label()),
        TriggerOn::UseItem { item } if !item.is_empty() => format!("{} {item}", on.label()),
        TriggerOn::Hour { hour } => format!("{} {}", on.label(), crate::entity::hour_text(*hour)),
        _ => on.label().to_string(),
    }
}

fn events_of(triggers: &[Trigger]) -> String {
    triggers.iter().map(|t| waits_for(&t.on)).collect::<Vec<_>>().join(", ")
}

/// A ring on the ground (fine enough for a big one).
fn ring(at: Vec2, r: f32, thickness: f32, color: Color) {
    draw_poly_lines(at.x, at.y, 64, r, 0.0, thickness, color);
}

impl Game {
    /// What is drawn over the world from the next frame on.
    pub fn set_overlays(&mut self, on: Overlays) {
        self.dev.overlays = on;
    }

    pub fn overlays(&self) -> Overlays {
        self.dev.overlays
    }

    /// The tiles that stop walking: red where they stop shots too, yellow where they are low.
    pub(super) fn draw_solid_tiles(&self, view: Rect) {
        let ts = self.ts();
        let m = &self.loaded.map;
        let x0 = (view.x / ts).floor().max(0.0) as u32;
        let y0 = (view.y / ts).floor().max(0.0) as u32;
        let x1 = ((view.x + view.w) / ts).ceil().min(m.width as f32) as u32;
        let y1 = ((view.y + view.h) / ts).ceil().min(m.height as f32) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * m.width + x) as usize;
                if self.loaded.solid[i] {
                    let c = if self.loaded.shot.get(i).copied().unwrap_or(true) { Color::new(1., 0., 0., 0.25) } else { Color::new(1., 0.85, 0., 0.25) };
                    draw_rectangle(x as f32 * ts, y as f32 * ts, ts, ts, c);
                }
            }
        }
    }

    /// The marks on the ground (the ground camera is set).
    pub(super) fn draw_overlays(&self, view: Rect) {
        let on = self.dev.overlays;
        if !on.any() || self.on_title() {
            return;
        }
        if on.hitboxes {
            self.draw_solid_tiles(view);
            self.overlay_hitboxes(view);
        }
        if on.zones {
            self.overlay_zones(view);
        }
        if on.senses {
            self.overlay_senses(view);
        }
        if on.paths {
            self.overlay_paths();
        }
        if on.spots {
            self.overlay_spots(view);
        }
    }

    fn overlay_zones(&self, view: Rect) {
        let ts = self.ts();
        for z in self.loaded.map.zones.iter() {
            let r = z.pixel_rect(ts);
            if !r.overlaps(&view) {
                continue;
            }
            let c = if z.triggers.is_empty() { ZONE } else { EVENT };
            match z.shape {
                crate::map::ZoneShape::Rectangle => {
                    draw_rectangle(r.x, r.y, r.w, r.h, faded(c, 0.12));
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, LINE * 2.0, c);
                }
                crate::map::ZoneShape::Round => {
                    draw_ellipse(r.center().x, r.center().y, r.w / 2.0, r.h / 2.0, 0.0, faded(c, 0.12));
                    draw_ellipse_lines(r.center().x, r.center().y, r.w / 2.0, r.h / 2.0, 0.0, LINE, c);
                }
            }
        }
        for (e, _) in self.with_events() {
            ring(e.body.pos, ts * 0.45, LINE, EVENT);
        }
    }

    /// The things here that are placed with events of their own (a definition's events are on every copy: not shown).
    fn with_events(&self) -> impl Iterator<Item = (&RtEntity, &[Trigger])> {
        self.loaded.entities.iter().filter(|e| e.active).filter_map(|e| Some((e, self.loaded.placed(e.uid)?.triggers.as_slice()))).filter(|(_, t)| !t.is_empty())
    }

    fn overlay_hitboxes(&self, view: Rect) {
        // The scenery's: round where it is round (a room: its wall), turned as it stands.
        let red = Color::new(1.0, 0.3, 0.2, 0.9);
        let outline = |t: crate::grid::Turned, c: Color| {
            let p = t.corners();
            for k in 0..4 {
                let (a, b) = (p[k], p[(k + 1) % 4]);
                draw_line(a.x, a.y, b.x, b.y, LINE, c);
            }
        };
        for i in self.loaded.decor_index.near(view.x, view.y, view.w, view.h, crate::project::TILE_SIZE as f32 * 2.0) {
            let d = &self.loaded.map.decor[i as usize];
            let Some(l) = self.loaded.decor_looks.get(d.def as usize).filter(|l| l.solid) else { continue };
            let (x, y, w, h) = l.rect_at(d);
            if let Some(t) = l.turned_at(d) {
                outline(t, red);
            } else if l.round || l.room.is_some() {
                draw_ellipse_lines(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, 0.0, LINE, red);
            } else {
                draw_rectangle_lines(x, y, w, h, LINE * 2.0, red);
            }
        }
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            // (What can be walked through is paler: an open door, a pickup.)
            let c = if e.solid || e.kind == EntityKind::Character { ORANGE } else { faded(ORANGE, 0.4) };
            match e.body.turned_at(e.body.pos) {
                Some(t) => outline(t, c),
                None => {
                    let r = e.body.rect();
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, LINE * 2.0, c);
                }
            }
        }
        let r = self.player().rect();
        draw_rectangle_lines(r.x, r.y, r.w, r.h, LINE * 2.0, GREEN);
    }

    fn overlay_spots(&self, view: Rect) {
        let ts = self.ts();
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop && view.contains(e.body.pos)) {
            let Some(d) = self.project.db.prop(&e.def) else { continue };
            for (spot, work) in [(d.use_spot_facing(e.body.facing), false), (d.work_spot_facing(e.body.facing), true)] {
                let Some((offset, facing)) = spot else { continue };
                let at = e.body.pos + Vec2::from(offset) * (ts / 32.0);
                let c = if work { EVENT } else { SPOT };
                draw_circle(at.x, at.y, ts * 0.14, c);
                let to = at + Vec2::from(facing.dir()) * ts * 0.5;
                draw_line(at.x, at.y, to.x, to.y, LINE * 1.5, c);
                draw_line(at.x, at.y, e.body.pos.x, e.body.pos.y, LINE * 0.6, faded(c, 0.6));
            }
        }
    }

    /// The way someone is walking now: the points still ahead (none: it stands), and whether it hunts.
    fn way_of(&self, e: &RtEntity) -> (Vec<Vec2>, bool) {
        let ts = self.ts();
        if let Some(to) = e.body.move_target {
            return (vec![to], false);
        }
        if let Some(f) = self.fight.as_ref().filter(|f| !f.walking.is_empty() && f.order.get(f.current).is_some_and(|o| o.who == e.who())) {
            return (f.walking.iter().map(|t| crate::grid::feet_spot(*t, ts)).collect(), false);
        }
        let tiles: &[crate::path::TilePos] = [
            e.follow.walker.path.as_slice(),
            self.nerves.way(e.uid),
            &e.ai.walker.path,
            e.routine.patrol.as_ref().map_or(&[], |p| p.walker.path.as_slice()),
            e.routine.schedule.as_ref().map_or(&[], |s| s.walker.path.as_slice()),
        ]
        .into_iter()
        .find(|p| !p.is_empty())
        .unwrap_or_default();
        if !tiles.is_empty() {
            return (tiles.iter().map(|t| crate::grid::feet_spot(*t, ts)).collect(), false);
        }
        // (A hunter runs straight at whom it sees, or to where it saw them last.)
        if e.ai.aggro > 0.0 && self.fight.is_none() {
            let to = e.ai.target.map_or(e.ai.last_seen, |w| self.who_pos(w));
            return (vec![to], true);
        }
        (Vec::new(), false)
    }

    fn overlay_paths(&self) {
        let ts = self.ts();
        let draw = |from: Vec2, way: &[Vec2], c: Color| {
            let mut at = from;
            for p in way {
                draw_line(at.x, at.y, p.x, p.y, LINE * 1.6, c);
                at = *p;
            }
            if !way.is_empty() {
                draw_circle(at.x, at.y, ts * 0.12, c);
            }
        };
        for e in self.loaded.entities.iter().filter(|e| e.walks()) {
            let (way, hunts) = self.way_of(e);
            draw(e.body.pos, &way, if hunts { HUNT } else { WAY });
        }
        // The hero's (or the member's who is walked) by a click.
        let (hero, _) = self.way_of(&self.loaded.entities.hero);
        draw(self.player().pos, &hero, GREEN);
        if let Some(o) = &self.mouse.order {
            let way: Vec<Vec2> = o.path.iter().map(|t| crate::grid::feet_spot(*t, ts)).collect();
            draw(self.walked_body().pos, &way, GREEN);
        }
    }

    /// The creatures that hunt the party when they notice it, with their sight in tiles.
    fn hunters(&self) -> impl Iterator<Item = (usize, &RtEntity, f32)> {
        self.loaded.entities.iter().enumerate().filter_map(|(i, e)| match e.behavior {
            Behavior::Chase { sight, .. } if e.walks() && e.companion.is_none() && (e.max_hp <= 0 || self.hp_of(e) > 0) => Some((i, e, sight)),
            _ => None,
        })
    }

    /// Of every hunter: its sight at its farthest (thin), how far it notices the one walked in the light they stand in
    /// (filled), half of that (behind walls and trees too), the closest from which it always does, and as far as its
    /// blindsight, tremorsense or truesight reaches.
    fn overlay_senses(&self, view: Rect) {
        let ts = self.ts();
        for (i, e, sight) in self.hunters() {
            let (at, far) = (e.body.pos, sight * ts);
            if !Rect::new(at.x - far, at.y - far, 2.0 * far, 2.0 * far).overlaps(&view) {
                continue;
            }
            let now = self.walked_sight(sight);
            draw_poly(at.x, at.y, 64, now, 0.0, faded(HUNT, 0.10));
            ring(at, far, LINE * 0.6, faded(HUNT, 0.6));
            ring(at, now, LINE * 1.4, HUNT);
            ring(at, now * 0.5, LINE * 0.8, faded(HUNT, 0.8));
            ring(at, NEAR_NOTICE.min(sight) * ts, LINE * 0.8, HUNT);
            let sense = self.sense_tiles(i).min(sight) * ts;
            if sense > 0.0 {
                ring(at, sense, LINE * 1.4, SENSE);
            }
        }
    }

    /// The names of what is marked, in the screen's points (over the finished world, under the HUD).
    pub(super) fn draw_overlay_labels(&self) {
        let on = self.dev.overlays;
        if !(on.zones || on.senses) || self.on_title() {
            return;
        }
        let _font = role(Role::Hud);
        let ts = self.ts();
        let view = self.view();
        let mut labels: Vec<(Vec2, String, Color)> = Vec::new();
        if on.zones {
            for z in &self.loaded.map.zones {
                let name = if z.name.is_empty() { z.kind.label().to_string() } else { format!("{} ({})", z.name, z.kind.label()) };
                let events = events_of(&z.triggers);
                let (text, c) = if events.is_empty() { (name, ZONE) } else { (format!("{name}: {events}"), EVENT) };
                labels.push((view.to_screen(z.pixel_rect(ts).center()), text, c));
            }
            for (e, triggers) in self.with_events() {
                labels.push((self.above(e.body.pos, -ts * 0.3), format!("{}: {}", e.said_as().1, events_of(triggers)), EVENT));
            }
        }
        if on.senses {
            for (i, e, sight) in self.hunters() {
                let tiles = |px: f32| format!("{:.1}", px / ts);
                let sense = self.sense_tiles(i).min(sight);
                let more = if sense > 0.0 { format!(", senses {sense:.1}") } else { String::new() };
                labels.push((self.above(e.body.pos, -ts * 0.3), format!("{}: sight {sight:.1}, now {}{more} tiles", e.said_as().1, tiles(self.walked_sight(sight))), HUNT));
            }
        }
        let (size, line) = (15.0, 19.0);
        let screen = Rect::new(0.0, 0.0, screen_width(), screen_height());
        let mut taken: Vec<Rect> = Vec::new();
        for (at, text, c) in labels.iter().filter(|l| screen.contains(l.0)) {
            let w = measure_plain(text, size).width + 8.0;
            let mut r = Rect::new((at.x - w / 2.0).round(), at.y.round(), w, line);
            // (Two at one place stand under each other.)
            for _ in 0..12 {
                let Some(t) = taken.iter().find(|t| t.overlaps(&r)) else { break };
                r.y = t.y + t.h;
            }
            taken.push(r);
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.7));
            draw_plain(text, r.x + 4.0, r.y + 14.0, size, *c);
        }
        // (The map's own events have no place on it: a list at the left edge.)
        if on.zones && !self.loaded.map.triggers.is_empty() {
            let mut y = (screen_height() * 0.45).round();
            let lines = std::iter::once(format!("{}: events of the map", self.loaded.map.name)).chain(self.loaded.map.triggers.iter().take(12).map(|t| waits_for(&t.on)));
            for (k, text) in lines.enumerate() {
                let w = measure_plain(&text, size).width + 8.0;
                draw_rectangle(8.0, y, w, line, Color::new(0.0, 0.0, 0.0, 0.7));
                draw_plain(&text, 12.0, y + 14.0, size, if k == 0 { WHITE } else { EVENT });
                y += line;
            }
        }
    }
}
