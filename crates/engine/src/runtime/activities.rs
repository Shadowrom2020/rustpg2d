//! Visible activities: characters seen fishing, hoeing, hammering, chopping, mining, sweeping,
//! reading or working at their spot (`ScheduleStop::activity` at a schedule stop,
//! `EntityInstance::activity` all day). They stay put facing their way with the tool in hand and
//! work in place; an activity aimed at a prop (`Activity::at`) puts them at that prop's work spot
//! (`PropDef::work_spot`), facing it. Small effects (the fishing line and bobber, soil specks,
//! sparks, chips, dust, a book) follow the time, so nothing is saved: a stroke's effect flies from
//! where the tool's head (the hand without a tool) is at the moment the clip marks as the stroke's
//! landing (`ClipMap::hit`; without a mark the clip's start), the clip's own length the stroke's. Talking to one pauses it for a moment (it turns to the player), then it goes
//! back to work.

use gfx::prelude::*;

use super::Game;
use crate::entity::{Activity, ActivityKind, Facing};

/// Seconds a talk interrupts the work.
pub(super) const TALK_PAUSE: f32 = 5.0;
/// Seconds per work stroke (hoe, hammer, axe, pickaxe, broom) of a figure without a clip for it;
/// 0: no strokes (no effect flies, no sound).
fn stroke(kind: ActivityKind) -> f32 {
    match kind {
        ActivityKind::Craft => 1.1,
        ActivityKind::Farm | ActivityKind::Chop | ActivityKind::Mine => 1.5,
        ActivityKind::Sweep => 0.9,
        ActivityKind::Fish | ActivityKind::Read | ActivityKind::Work => 0.0,
    }
}

/// Where in a stroke of `period` seconds that lands `hit` (0..1 of it) the clock `clock` is: 0 at
/// the landing, growing to 1 at the next.
fn since_landing(clock: f32, period: f32, hit: f32) -> f32 {
    (clock / period - hit).rem_euclid(1.0)
}

impl Game {
    /// What character `i` is doing now (and the way it faces), if anything: at a schedule stop
    /// it has reached, or all day without a schedule; not while walking, on furniture or just
    /// talked to.
    pub(super) fn current_activity(&self, i: usize) -> Option<(Activity, Facing)> {
        if self.loaded.entities[i].routine.act_pause > 0.0 {
            return None;
        }
        self.activity_here(i)
    }

    /// The activity character `i` has at its spot now, also while a talk pauses it.
    fn activity_here(&self, i: usize) -> Option<(Activity, Facing)> {
        let e = &self.loaded.entities[i];
        if !e.active || e.away || e.routine.npc_seat.is_some() || e.companion.is_some() {
            return None;
        }
        let (a, facing) = match e.routine.schedule.as_ref().filter(|s| s.on) {
            Some(s) => {
                let stop = s.current.and_then(|k| s.stops.get(k)).filter(|_| s.arrived)?;
                (stop.activity.clone()?, stop.facing.unwrap_or(e.act_facing))
            }
            None => (e.routine.activity.clone()?, e.act_facing),
        };
        // (At a prop's work spot: facing it.)
        let facing = self.work_spot(&a).map_or(facing, |s| s.1);
        Some((a, facing))
    }

    /// Where a character working at activity `a` stands, and the way it faces: the work spot of
    /// the prop it names on this map (`Activity::at`, `PropDef::work_spot` turned with the copy).
    /// None when it works at nothing, or at something without a work spot.
    pub(super) fn work_spot(&self, a: &Activity) -> Option<(Vec2, Facing)> {
        if a.at.is_empty() {
            return None;
        }
        let p = self.loaded.entities.iter().find(|e| e.active && e.kind == crate::entity::EntityKind::Prop && e.name == a.at)?;
        let (offset, facing) = self.project.db.prop(&p.def)?.work_spot_facing(p.body.facing)?;
        Some((p.body.pos + Vec2::from(offset) * (self.ts() / 32.0), facing))
    }

    /// Character `i` leaves the work spot it stepped to: back where it stood (a new stop, its
    /// schedule stopped).
    pub(super) fn leave_work(&mut self, i: usize) {
        if let Some(p) = self.loaded.entities[i].routine.work_from.take() {
            self.loaded.entities[i].body.pos = p;
            self.occupy(i);
        }
    }

    /// The animation character `i` plays at activity `a`: the activity's own (`Activity::anim`)
    /// when its model has a clip for it, else its kind's.
    pub(super) fn activity_anim(&self, i: usize, a: &Activity) -> &'static str {
        if !a.anim.is_empty() && self.has_anim(&self.loaded.entities[i].person.appearance, &a.anim) {
            return super::routes::interned(&a.anim);
        }
        a.kind.id()
    }

    /// A stroke of character `i` at activity `a`: its length in seconds and where in it (0..1) the
    /// stroke lands. A model's clip gives both (its loop, its `hit` mark; none: the start), else
    /// the kind's stroke from its start. Length 0: no strokes (fishing, reading, *Work*).
    fn stroke_of(&self, i: usize, a: &Activity) -> (f32, f32) {
        if stroke(a.kind) <= 0.0 {
            return (0.0, 0.0);
        }
        let model = self.look(&self.loaded.entities[i].person.appearance).model;
        let anim = self.activity_anim(i, a);
        let models = &self.assets.models;
        match models.cycle_seconds(&model, anim) {
            Some(len) => (len, models.clip_map(&model, anim).and_then(|c| c.hit).unwrap_or(0.0).clamp(0.0, 1.0)),
            None => (stroke(a.kind), 0.0),
        }
    }

    /// Where character `i`'s stroke at activity `a` is in its pose at `at` seconds of its work
    /// clock: the far end of its tool (the hammer's head), else its right hand; in the upright
    /// space at its feet. None without a pose (no model, not made yet).
    fn stroke_point(&self, i: usize, a: &Activity, facing: Facing, at: f32) -> Option<Vec2> {
        let e = &self.loaded.entities[i];
        let tool = (!a.tool.is_empty()).then_some(a.tool.as_str());
        let gear = self.character_gear(self.gear_of(e), &e.person.carrying, tool);
        let cell = self.model_cell_at(&e.person.appearance, &gear, (facing, super::paperdoll::Anim::Extra(self.activity_anim(i, a), 0)), 0, at)?;
        let p = tool.and_then(|t| cell.tips.iter().find(|(id, _)| id == t)).map_or(cell.grips[0], |(_, p)| *p);
        Some(e.body.pos + (p - cell.feet) / cell.px * self.look_size(&e.person.appearance))
    }

    /// The clock character `i` works by (seconds): the game's, shifted by its uid so neighbours
    /// don't strike together. Its strokes, their effects and its model's activity clip run on it.
    pub(super) fn work_clock(&self, i: usize) -> f32 {
        get_time() as f32 + (self.loaded.entities[i].uid % 1024) as f32 * 0.37
    }

    /// Keeps character `i` at work: still, facing its way; the stroke sounds near the player.
    /// Returns true if it is busy with an activity (nothing else moves it).
    pub(super) fn activity_step(&mut self, i: usize, dt: f32) -> bool {
        {
            let e = &mut self.loaded.entities[i];
            e.routine.act_pause = (e.routine.act_pause - dt).max(0.0);
        }
        // Paused by a talk: it waits where it is (facing the player).
        if self.loaded.entities[i].routine.act_pause > 0.0 {
            return self.activity_here(i).is_some();
        }
        let Some((a, facing)) = self.current_activity(i) else { return false };
        // At what it works at: on its work spot (where it stood is kept for leaving).
        if let Some((spot, _)) = self.work_spot(&a) {
            let e = &mut self.loaded.entities[i];
            if e.body.pos.distance(spot) > 0.01 {
                e.routine.work_from.get_or_insert(e.body.pos);
                e.body.pos = spot;
                self.occupy(i);
            }
        }
        let ts = self.ts();
        let clock = self.work_clock(i);
        let (period, hit) = self.stroke_of(i, &a);
        let hero = self.player().pos;
        let e = &mut self.loaded.entities[i];
        e.body.facing = facing;
        e.body.moving = false;
        if period > 0.0 {
            // A new stroke lands: its sound, and where the tool is now (the pose of the landing,
            // which the frame draws too: asked once a stroke, not every frame for a past moment).
            let cycle = (clock / period - hit).floor() as u32;
            let dist = e.body.pos.distance(hero);
            if cycle != e.routine.act_cycle {
                e.routine.act_cycle = cycle;
                if dist < ts * 4.0 && matches!(a.kind, ActivityKind::Craft | ActivityKind::Chop | ActivityKind::Mine) {
                    self.audio.play(&self.project.config.sfx.hit);
                }
                // (Only near enough to be seen: a pose costs.)
                let land = if dist < ts * 16.0 { self.stroke_point(i, &a, facing, clock) } else { None };
                let e = &mut self.loaded.entities[i];
                e.routine.act_land = land.map(|p| p - e.body.pos);
            }
        }
        true
    }

    /// The tool character `i` holds while working at its activity (instead of its weapon).
    pub(super) fn activity_tool(&self, i: usize) -> Option<String> {
        // (A member walked alone gathering: the axe or pick of its stroke, 0.44, as the hero's `player_tool_in_use`.)
        let uid = self.loaded.entities[i].uid;
        if let Some(s) = self.gathering.stroke.as_ref().filter(|s| s.by == Some(uid) && !s.item.is_empty()) {
            return Some(s.item.clone());
        }
        let (a, _) = self.current_activity(i)?;
        (!a.tool.is_empty()).then(|| a.tool.clone())
    }

    /// The walk column character `i` is drawn with while working (strokes swing the arms).
    pub(super) fn activity_frame(&self, i: usize) -> Option<u32> {
        let (a, _) = self.current_activity(i)?;
        let (period, hit) = self.stroke_of(i, &a);
        if period <= 0.0 {
            return Some(0);
        }
        let u = since_landing(self.work_clock(i), period, hit);
        Some(if u < 0.25 { 1 } else if u < 0.5 { 2 } else { 0 })
    }

    /// The effects of the characters at work (world space, after the entities).
    pub(super) fn draw_activities(&self) {
        let ts = self.ts();
        let k = ts / 32.0;
        for i in 0..self.loaded.entities.len() {
            let Some((a, facing)) = self.current_activity(i) else { continue };
            let e = &self.loaded.entities[i];
            // (Standing at its feet; directions as the screen shows them: `render::iso`.)
            set_camera(&self.view().upright(e.body.pos));
            let dir = crate::render::iso::lay(Vec2::from(facing.dir()));
            let clock = self.work_clock(i);
            match a.kind {
                ActivityKind::Fish => {
                    let tool = self.activity_tool(i);
                    let gear = self.character_gear(self.gear_of(e), &e.person.carrying, tool.as_deref());
                    let pose = (facing, super::paperdoll::Anim::Extra(self.activity_anim(i, &a), self.activity_frame(i).unwrap_or(0)));
                    let tip = tool.as_deref().and_then(|t| self.held_tip(&e.person.appearance, e.body.pos, &gear, (pose, clock), t)).unwrap_or_else(|| rod_tip(e.body.pos, facing, k));
                    let bob = e.body.pos + dir * ts * 1.7 + vec2(0.0, (clock * 2.5).sin() * 1.5 * k);
                    draw_line(tip.x, tip.y, bob.x, bob.y, 1.0 * k, Color::new(0.9, 0.9, 0.9, 0.8));
                    draw_circle(bob.x, bob.y, 3.0 * k, Color::new(0.9, 0.15, 0.1, 1.0));
                    draw_circle(bob.x, bob.y - 1.5 * k, 1.8 * k, WHITE);
                    // Now and then a ring on the water.
                    let u = (clock / 6.0).fract();
                    if u < 0.3 {
                        draw_circle_lines(bob.x, bob.y + 2.0 * k, (4.0 + u * 30.0) * k, 1.0 * k, Color::new(0.85, 0.95, 1.0, 0.7 * (1.0 - u / 0.3)));
                    }
                }
                ActivityKind::Read => {
                    // An open book held in front (a book item with a 3D model as the tool is in the hands instead).
                    let c = e.body.pos - vec2(0.0, 23.0 * k) + dir * 4.0 * k;
                    if facing != Facing::Up && flat_book(&self.project.db, &a) {
                        draw_rectangle(c.x - 8.0 * k, c.y - 5.0 * k, 16.0 * k, 9.0 * k, Color::new(0.08, 0.06, 0.1, 1.0));
                        draw_rectangle(c.x - 7.5 * k, c.y - 4.5 * k, 15.0 * k, 8.0 * k, Color::new(0.5, 0.18, 0.12, 1.0));
                        draw_rectangle(c.x - 6.5 * k, c.y - 4.0 * k, 6.0 * k, 6.5 * k, Color::new(0.97, 0.95, 0.88, 1.0));
                        draw_rectangle(c.x + 0.5 * k, c.y - 4.0 * k, 6.0 * k, 6.5 * k, Color::new(0.93, 0.9, 0.82, 1.0));
                        // Lines of text, and a page turning now and then.
                        for l in 0..3 {
                            let y = c.y - 2.5 * k + l as f32 * 1.8 * k;
                            draw_line(c.x - 5.5 * k, y, c.x - 1.5 * k, y, 0.6 * k, Color::new(0.4, 0.4, 0.45, 0.8));
                            draw_line(c.x + 1.5 * k, y, c.x + 5.5 * k, y, 0.6 * k, Color::new(0.4, 0.4, 0.45, 0.8));
                        }
                        let u = (clock / 7.0).fract();
                        if u < 0.08 {
                            let w = 6.0 * k * (1.0 - u / 0.04).abs();
                            draw_rectangle(c.x, c.y - 4.5 * k, w, 7.0 * k, Color::new(1.0, 0.98, 0.92, 1.0));
                        }
                    }
                }
                ActivityKind::Work => {}
                kind => {
                    // Particles thrown up where each stroke lands (the tool's head as the clip
                    // marks the moment), for a while after.
                    let (period, hit) = self.stroke_of(i, &a);
                    if period <= 0.0 {
                        continue;
                    }
                    let u = since_landing(clock, period, hit);
                    if u > 0.45 {
                        continue;
                    }
                    // (Where the stroke landed, as `activity_step` found it; without a pose: on the
                    // ground in front.)
                    let front = e.routine.act_land.map_or_else(|| e.body.pos + dir * ts * 0.75 - vec2(0.0, 4.0 * k), |o| e.body.pos + o);
                    let (col, n, rise) = match kind {
                        ActivityKind::Farm => (Color::new(0.62, 0.45, 0.28, 1.0), 5, 18.0),
                        ActivityKind::Craft => (Color::new(1.0, 0.8, 0.25, 1.0), 6, 22.0),
                        ActivityKind::Chop => (Color::new(0.65, 0.45, 0.22, 1.0), 4, 16.0),
                        ActivityKind::Mine => (Color::new(0.6, 0.6, 0.62, 1.0), 4, 16.0),
                        _ => (Color::new(0.75, 0.72, 0.65, 0.7), 3, 6.0),
                    };
                    let fade = 1.0 - u / 0.45;
                    for p in 0..n {
                        let ang = -std::f32::consts::FRAC_PI_2 + (p as f32 - n as f32 / 2.0) * 0.45;
                        let d = u * 40.0 * k;
                        let pos = front + Vec2::from_angle(ang) * d + vec2(0.0, u * u * rise * 6.0 * k - rise * u * k);
                        if kind == ActivityKind::Sweep {
                            draw_circle(pos.x, pos.y, (2.0 + u * 6.0) * k, Color::new(col.r, col.g, col.b, col.a * fade));
                        } else {
                            draw_rectangle(pos.x, pos.y, 2.2 * k, 2.2 * k, Color::new(col.r, col.g, col.b, fade));
                        }
                    }
                }
            }
        }
        set_camera(&self.camera());
    }

    /// `status()`: characters at work now (`name:kind@x,y`).
    pub(super) fn activities_status(&self) -> Vec<String> {
        (0..self.loaded.entities.len())
            .filter_map(|i| {
                let (a, _) = self.current_activity(i)?;
                let e = &self.loaded.entities[i];
                let t = self.tile_of(e.body.pos);
                Some(format!("{}:{}@{},{}", if e.name.is_empty() { &e.def } else { &e.name }, a.kind.id(), t.0, t.1))
            })
            .collect()
    }

    /// `status()`'s `work=`: what each character at work on this map does and at what, as
    /// `who:kind:anim>clip@thing/stop`: the activity's kind, the animation it plays and its model's
    /// clip for it (`-`: none, the figure stands), the prop it works at (`-`: nothing; `+spot` when
    /// it stands at that prop's work spot) and its schedule stop's hour (`-`: all day, no schedule).
    pub(super) fn work_status(&self) -> Vec<String> {
        (0..self.loaded.entities.len())
            .filter_map(|i| {
                let (a, facing) = self.current_activity(i)?;
                let e = &self.loaded.entities[i];
                let anim = self.activity_anim(i, &a);
                let model = self.look(&e.person.appearance).model;
                let clip = self.assets.models.clip_map(&model, anim).map_or("-".to_string(), |c| c.clip.clone());
                let thing = if a.at.is_empty() { "-".to_string() } else if self.work_spot(&a).is_some() { format!("{}+spot", a.at) } else { a.at.clone() };
                let stop = e.routine.schedule.as_ref().filter(|s| s.on).and_then(|s| s.current.and_then(|k| s.stops.get(k))).map_or("-".to_string(), |s| s.time_text());
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                Some(format!("{who}:{}:{anim}>{clip}@{thing}/{stop}:{}", a.kind.id(), facing.label().to_lowercase()))
            })
            .collect()
    }
}

/// Whether reading activity `a` shows the drawn flat book: not when its tool is an item with a 3D
/// model, which the reader holds instead.
pub(super) fn flat_book(db: &crate::defs::Database, a: &Activity) -> bool {
    a.tool.is_empty() || db.item(&a.tool).is_none_or(|d| d.model.is_none())
}

/// Where a fishing line leaves a rod held by a character standing at `feet` facing `facing`
/// (32 x 48 character layout; `k` = tile size / 32).
pub(super) fn rod_tip(feet: Vec2, facing: Facing, k: f32) -> Vec2 {
    let off = match facing {
        Facing::Down => vec2(-13.0, 0.0),
        Facing::Up => vec2(14.0, -42.0),
        Facing::Right => vec2(13.0, -36.0),
        Facing::Left => vec2(-13.0, -36.0),
    };
    feet + off * k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{EntityInstance, EntityKind, ScheduleStop};

    #[test]
    fn activities_in_ron() {
        // Stops and placed characters from before activities have none.
        let s: ScheduleStop = ron::from_str("(hour: 7.0, x: 1, y: 2)").unwrap();
        assert!(s.activity.is_none());
        let mut e = EntityInstance::new(3, EntityKind::Character, "villager", 1.0, 2.0);
        e.activity = Some(Activity { kind: ActivityKind::Fish, tool: "fishing_rod".into(), anim: String::new(), at: String::new() });
        let back: EntityInstance = ron::from_str(&ron::to_string(&e).unwrap()).unwrap();
        assert_eq!(back.activity, e.activity);
        assert_eq!(ActivityKind::ALL.iter().map(|k| k.id()).collect::<Vec<_>>(), ["fish", "farm", "craft", "chop", "mine", "sweep", "read", "work"]);
        // The rod's tip is above the feet and to the side it faces.
        let tip = rod_tip(vec2(100.0, 100.0), Facing::Right, 1.0);
        assert!(tip.x > 100.0 && tip.y < 100.0);
        // Its own animation and what it works at: written only when set.
        let knead: Activity = ron::from_str("(kind: Work, anim: \"knead\", at: \"dough_table\")").unwrap();
        assert_eq!((knead.anim.as_str(), knead.at.as_str(), knead.tool.as_str()), ("knead", "dough_table", ""));
        assert!(!ron::to_string(&back.activity).unwrap().contains("anim"));
    }

    #[test]
    fn a_stroke_lands_where_its_clip_marks_it() {
        // At the mark the stroke has just landed; just before it, the stroke is nearly over.
        assert!(since_landing(0.33, 1.1, 0.3) < 1e-4);
        assert!(since_landing(0.32, 1.1, 0.3) > 0.99);
        // Without a mark (0): from the clip's start, as before clips had marks.
        assert!((since_landing(1.1 * 7.25, 1.1, 0.0) - 0.25).abs() < 1e-3);
        // Fishing, reading and plain work throw nothing.
        assert!([ActivityKind::Fish, ActivityKind::Read, ActivityKind::Work].iter().all(|k| stroke(*k) == 0.0));
    }

    #[test]
    fn a_reader_holding_a_book_model_shows_no_flat_book() {
        use crate::defs::{Database, HoldStyle, ItemDef, ItemModel};
        let mut db = Database::default();
        db.items.push(ItemDef { id: "scroll".into(), ..Default::default() });
        let model = ItemModel { file: "models/open_book.glb".into(), grip: [6.0, 4.0, -4.0], axis: [0.0, -0.42, -0.91], size: 10.0, front: [0.0, 0.91, -0.42], hold: HoldStyle::Hang };
        db.items.push(ItemDef { id: "open_book".into(), model: Some(model), ..Default::default() });
        db.reindex();
        let read = |tool: &str| Activity { kind: ActivityKind::Read, tool: tool.into(), anim: String::new(), at: String::new() };
        // No tool, a tool without a model, a tool the project lacks: the drawn book, as before.
        assert!(flat_book(&db, &read("")));
        assert!(flat_book(&db, &read("scroll")));
        assert!(flat_book(&db, &read("gone")));
        // A book with a 3D model is held in the hands instead.
        assert!(!flat_book(&db, &read("open_book")));
    }
}
