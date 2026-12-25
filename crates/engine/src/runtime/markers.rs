//! Quest markers: where the current stage of each active quest leads (`QuestDef::targets`: a
//! placed character, prop or zone by name on a map). On screen a bobbing marker over the target;
//! off screen an arrow at the screen's edge pointing to it; a target on another map is shown at
//! the exit leading there (a portal, a transition or a map edge). The world map pins the same
//! spots. Players switch them off in *Options › Quest markers*.

use gfx::prelude::*;

use super::Game;
use crate::entity::EntityKind;
use crate::map::ZoneKind;
use crate::quest::QuestStatus;

/// A spot a quest leads to on the current map.
#[derive(Clone, Debug)]
pub(super) struct Marker {
    /// The quest's id and title.
    pub quest: String,
    pub title: String,
    /// World pixels: the point (on the ground) the marker hangs over.
    pub pos: Vec2,
    /// How high over it (world pixels of something upright).
    pub lift: f32,
    /// The target's map, when the marker stands at the exit leading there.
    pub via: Option<String>,
}

const GOLD_MARK: Color = Color::new(1.0, 0.82, 0.25, 1.0);

/// A diamond with a dark rim, centred on `c`.
fn diamond(c: Vec2, r: f32, fill: Color) {
    let rim = Color::new(0.15, 0.1, 0.05, fill.a);
    let p = |k: f32| [vec2(c.x, c.y - k), vec2(c.x + k * 0.7, c.y), vec2(c.x, c.y + k), vec2(c.x - k * 0.7, c.y)];
    let (o, i) = (p(r + 2.0), p(r));
    draw_triangle(o[0], o[1], o[2], rim);
    draw_triangle(o[0], o[2], o[3], rim);
    draw_triangle(i[0], i[1], i[2], fill);
    draw_triangle(i[0], i[2], i[3], fill);
}

impl Game {
    /// Where the active quests' current stages lead on this map, as markers.
    pub(super) fn quest_markers(&self) -> Vec<Marker> {
        let m = &self.loaded.map;
        let ts = self.ts();
        let mut out = Vec::new();
        let mut quests: Vec<(&String, &crate::quest::QuestProgress)> = self.world.story.quests.iter().filter(|(_, p)| p.status == QuestStatus::Active).collect();
        quests.sort_by_key(|q| std::cmp::Reverse(q.1.order));
        for (id, p) in quests {
            let Some(def) = self.project.db.quests.iter().find(|q| q.id == *id) else { continue };
            let title = self.world.expand_text(&def.title);
            // A Talk step: over the character it waits for, when it is here; while its conditions
            // don't hold yet (the loaf isn't baked), at what to fetch or make first instead.
            let mut target = def.target_of(p.stage);
            if let Some(who) = def.talk_to(p.stage) {
                if self.quest_watch.talk_ready.contains(id) {
                    if let Some(e) = self.loaded.entities.iter().find(|e| e.active && e.kind == EntityKind::Character && (e.name == who || e.def == who)) {
                        let look = self.look(&e.person.appearance);
                        let h = self.project.db.model(&look.model).map_or(ts * 1.4, |m| m.height) * self.look_size(&e.person.appearance);
                        out.push(Marker { quest: id.clone(), title, pos: e.body.pos, lift: h + ts * 0.25, via: None });
                        continue;
                    }
                } else {
                    target = def.step(p.stage).map(|s| &s.first_to).filter(|t| !t.is_empty());
                }
            }
            let Some(t) = target else { continue };
            let (map, name) = (t.map.trim(), t.name.trim());
            if map == m.name {
                // The target here: a placed entity (over its head), else a zone (its middle).
                let entity = self.loaded.entities.iter().find(|e| e.active && e.name == name).map(|e| {
                    // Over a character's head (its model's standing height), a prop's top.
                    let h = if e.kind == EntityKind::Character {
                        let look = self.look(&e.person.appearance);
                        self.project.db.model(&look.model).map_or(ts * 1.4, |m| m.height) * self.look_size(&e.person.appearance)
                    } else {
                        ts
                    };
                    (e.body.pos, h + ts * 0.25)
                });
                let zone = || m.zones.iter().find(|z| z.name == name).map(|z| (z.pixel_rect(ts).center(), 0.0));
                if let Some((pos, lift)) = entity.or_else(zone) {
                    out.push(Marker { quest: id.clone(), title, pos, lift, via: None });
                }
            } else {
                // Elsewhere: the nearest exit leading to its map, else to the first map on the
                // way there (two maps away: the village's gate to the forest for the mine).
                let me = self.player().pos;
                let way = self.quest_watch.hops.get(map).map_or(map, String::as_str);
                let exits = m.zones.iter().filter_map(|z| match &z.kind {
                    ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. } if target_map == way => Some(z.pixel_rect(ts).center()),
                    _ => None,
                });
                let edges = crate::map::Edge::ALL.into_iter().filter_map(|e| {
                    let link = m.edges.get(e)?;
                    (link.target_map == way).then(|| m.edges.strip_rect(e, m.width, m.height, ts)).flatten().map(|r| r.center())
                });
                if let Some(pos) = exits.chain(edges).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))) {
                    out.push(Marker { quest: id.clone(), title, pos, lift: 0.0, via: Some(map.to_string()) });
                }
            }
        }
        out
    }

    /// Whether the quest markers (the targets' diamonds and arrows, the `!` over quest givers) are
    /// drawn: switched on in the options, and not while the interface is hidden (H, `hide_ui()`,
    /// a cut-scene) -- they are part of it.
    pub(super) fn quest_marks_shown(&self) -> bool {
        self.settings.quest_markers && !self.on_title() && !self.cutscene_active() && !self.hud.hidden
    }

    /// The markers in the world (screen space, over the world; `cam` = the world's camera):
    /// bobbing over targets on screen, arrows at the screen's edge for the others.
    pub(super) fn draw_quest_markers(&self, cam: &Camera2D) {
        if !self.quest_marks_shown() {
            return;
        }
        let markers = self.quest_markers();
        if markers.is_empty() {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        let margin = 26.0;
        let t = get_time() as f32;
        for (k, mk) in markers.iter().enumerate() {
            let _ = cam;
            let p = self.above(mk.pos, mk.lift);
            if p.x > margin && p.x < sw - margin && p.y > margin && p.y < sh - margin {
                let bob = (t * 3.0 + k as f32).sin() * 3.0;
                diamond(vec2(p.x, p.y - 10.0 + bob), 9.0, GOLD_MARK);
            } else {
                // Off screen: an arrow at the edge, pointing from the screen's middle to it.
                let c = vec2(sw / 2.0, sh / 2.0);
                let dir = (p - c).normalize_or_zero();
                if dir == Vec2::ZERO {
                    continue;
                }
                let s = ((sw / 2.0 - margin) / dir.x.abs().max(1e-3)).min((sh / 2.0 - margin) / dir.y.abs().max(1e-3));
                let tip = c + dir * s;
                let n = vec2(-dir.y, dir.x);
                let rim = Color::new(0.15, 0.1, 0.05, 1.0);
                draw_triangle(tip + dir * 3.0, tip - dir * 20.0 + n * 12.0, tip - dir * 20.0 - n * 12.0, rim);
                draw_triangle(tip, tip - dir * 17.0 + n * 9.0, tip - dir * 17.0 - n * 9.0, GOLD_MARK);
                diamond(tip - dir * 30.0, 6.0, GOLD_MARK);
            }
        }
    }

    /// `markers=` for `status`: quest@x,y (tiles) or quest>map@x,y (at the exit to that map).
    pub(super) fn markers_status(&self) -> Vec<String> {
        if !self.settings.quest_markers {
            return Vec::new();
        }
        let ts = self.ts();
        self.quest_markers()
            .into_iter()
            .map(|m| {
                let (x, y) = ((m.pos.x / ts) as i32, (m.pos.y / ts) as i32);
                match m.via {
                    Some(map) => format!("{}>{map}@{x},{y}", m.quest),
                    None => format!("{}@{x},{y}", m.quest),
                }
            })
            .collect()
    }
}
