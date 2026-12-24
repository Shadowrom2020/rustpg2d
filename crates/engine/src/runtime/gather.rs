//! Gathering and regrowing props. A prop with `PropDef::gather` (an ore vein, a tree) is hit
//! with E or a melee attack while the player has its tool kind (equipped, held or carried):
//! after enough hits (fewer with a *Gathering* skill) its loot table rolls and it switches to
//! its "used up" state. A prop with `PropDef::regrow` turns from one state into another once
//! enough in-game hours have passed since it changed (`EntityState::changed_at`), also while
//! the player was elsewhere: checked on entering a map and every second.

use gfx::prelude::*;

use super::Game;
use crate::entity::EntityKind;

/// Gathering as it is seen, and the look for what grew again.
#[derive(Default)]
pub(super) struct Gathering {
    /// Chips flying off gathered props.
    pub(super) chips: Vec<Chip>,
    /// The hero's gathering stroke playing now (`chop`, `mine`).
    pub(super) stroke: Option<Stroke>,
    /// Seconds to the next check of regrowing props.
    pub(super) regrow_timer: f32,
}

/// Hits are forgotten after this many seconds without one.
const FORGET: f32 = 4.0;

/// The clip a gathering hit with a tool of `kind` plays: `mine` for a pick (`pickaxe`, `pick`,
/// a kind named for mining), `chop` for an axe (`axe`, `hatchet`, a kind named for chopping or
/// felling); None for any other kind (a sickle, a shovel) and gathering by hand. Decided by the
/// tool kind's name, so any item of such a kind plays it.
pub(super) fn stroke_clip(kind: &str) -> Option<&'static str> {
    let k = kind.to_ascii_lowercase();
    if k.contains("pick") || k.contains("mine") || k.contains("mining") {
        Some("mine")
    } else if k.contains("axe") || k.contains("hatchet") || k.contains("chop") || k.contains("fell") {
        Some("chop")
    } else {
        None
    }
}

/// A gathering stroke of the one who acts (the hero, a member walked alone): its clip, played once over `len`
/// seconds, with the tool in hand.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stroke {
    pub clip: &'static str,
    /// Who strikes: None = the hero, else the party member's uid (0.44).
    pub by: Option<u32>,
    /// The item of the tool kind the hero has (worn first, else carried): held while it plays.
    pub item: String,
    pub t: f32,
    pub len: f32,
}

impl Stroke {
    /// The pose `t` seconds into the stroke.
    pub(super) fn anim(&self) -> crate::render::character::Anim {
        crate::render::character::Anim::Once(self.clip, ((self.t / self.len.max(0.05)).clamp(0.0, 1.0) * 1000.0) as u16)
    }
}

/// A chip flying off a hit prop.
#[derive(Clone, Debug)]
pub(super) struct Chip {
    pos: Vec2,
    vel: Vec2,
    t: f32,
    color: Color,
}

impl Game {
    /// Whether prop `i` can be gathered from now (it gathers and isn't used up).
    pub(super) fn gatherable(&self, i: usize) -> Option<crate::defs::Gather> {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop || !e.active {
            return None;
        }
        let d = self.project.db.prop(&e.def)?;
        let g = d.gather.clone()?;
        let used_up = !g.then_state.is_empty() && d.state_index(&g.then_state) == Some(e.state);
        (!used_up).then_some(g)
    }

    /// Hits prop `i` needs.
    fn hits_needed(&self, g: &crate::defs::Gather) -> u32 {
        g.hits.max(1)
    }

    /// E or a swing at prop `i`: a gathering hit if it gathers, by the one who acts (the hero, a member walked alone:
    /// its own tool, the yield into its own bag). Returns true if it does (the interaction is used up by it, also when
    /// the tool is missing).
    pub(super) fn gather_hit(&mut self, i: usize) -> bool {
        let Some(g) = self.gatherable(i) else { return false };
        let who = self.actor();
        if !g.tool.is_empty() && self.tool_of_kind(who, &g.tool).is_none() {
            let what = self.project.db.prop(&self.loaded.entities[i].def).map_or(String::new(), |d| d.name.clone());
            // (A member walked alone: named, 0.44.)
            let (tool, what) = (&g.tool, what.to_lowercase());
            let line = match who {
                super::who::Who::HERO => format!("You need a {tool} for the {what}."),
                w => format!("{} needs a {tool} for the {what}.", self.who_name(w)),
            };
            self.ui.toast(line);
            return true;
        }
        let need = self.hits_needed(&g);
        let e = &mut self.loaded.entities[i];
        let hits = e.prop.gather.map_or(0, |(h, _)| h) + 1;
        e.prop.gather = Some((hits, 0.0));
        let pos = e.body.pos;
        self.start_stroke(&g.tool, pos);
        let hit = self.project.config.sfx.hit.clone();
        self.sound_from(&hit, pos);
        self.spawn_chips(pos, i);
        if hits < need {
            return true;
        }
        // Done: the loot, then the used-up state.
        self.loaded.entities[i].prop.gather = None;
        let drops = crate::defs::roll_loot(&g.loot, || rand::gen_range(0.0, 1.0), |a, b| rand::gen_range(a, b + 1));
        if drops.is_empty() {
            self.ui.toast("Nothing useful this time.".into());
        }
        // (No room: at the feet of the one who gathered.)
        for (item, n) in drops {
            self.actor_gets(&item, n);
        }
        if !g.then_state.is_empty() {
            self.set_prop_state(i, &g.then_state);
        }
        true
    }

    /// The one walked turns to what it gathers from (at `at`) and plays the tool kind's stroke
    /// ([`stroke_clip`]) when its model has that clip; nothing plays without one.
    fn start_stroke(&mut self, kind: &str, at: Vec2) {
        let me = self.walked_body_mut();
        let d = at - me.pos;
        if let Some(f) = crate::entity::Facing::from_vec(d.x, d.y) {
            me.facing = f;
        }
        let Some(clip) = stroke_clip(kind) else { return };
        let by = self.walked().map(|m| self.loaded.entities[m].uid);
        let look = match self.walked() {
            Some(m) => Some(self.loaded.entities[m].person.appearance.clone()),
            None => self.player_appearance(),
        };
        let Some(model) = look.map(|a| self.look(&a).model) else { return };
        let Some(len) = self.assets.models.cycle_seconds(&model, clip) else { return };
        let who = by.map_or(super::who::Who::HERO, super::who::Who::of);
        let item = self.tool_of_kind(who, kind).unwrap_or_default();
        self.gathering.stroke = Some(Stroke { clip, by, item, t: 0.0, len });
    }

    /// A few chips in the colors of the prop's picture's middle, flying up and falling.
    fn spawn_chips(&mut self, pos: Vec2, i: usize) {
        let u = self.u();
        let color = self.project.db.prop(&self.loaded.entities[i].def).map_or(GRAY, |d| if d.id.contains("tree") || d.id.contains("log") { Color::new(0.55, 0.38, 0.2, 1.0) } else { Color::new(0.6, 0.58, 0.55, 1.0) });
        for k in 0..6 {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32 - 2.5) * 0.35 + rand::gen_range(-0.15, 0.15);
            let speed = rand::gen_range(40.0, 80.0) * u / 2.0;
            self.gathering.chips.push(Chip { pos: pos - vec2(0.0, 10.0 * u), vel: Vec2::from_angle(a) * speed, t: 0.0, color });
        }
    }

    /// Chips fly and fade; hits are forgotten after a pause; regrowing props are checked.
    pub(super) fn update_gather(&mut self, dt: f32) {
        let g = 220.0 * self.u() / 2.0;
        for c in &mut self.gathering.chips {
            c.t += dt;
            c.vel.y += g * dt;
            c.pos += c.vel * dt;
        }
        self.gathering.chips.retain(|c| c.t < 0.5);
        // The stroke plays to its end; walking off ends it.
        let moving = match self.gathering.stroke.as_ref().and_then(|s| s.by) {
            Some(uid) => self.loaded.entities.iter().any(|e| e.uid == uid && e.body.moving),
            None => self.player().moving,
        };
        if let Some(s) = &mut self.gathering.stroke {
            s.t += dt;
            if s.t >= s.len || moving {
                self.gathering.stroke = None;
            }
        }
        for e in &mut self.loaded.entities {
            let Some(p) = e.prop.get_mut() else { continue };
            if let Some((_, since)) = &mut p.gather {
                *since += dt;
                if *since > FORGET {
                    p.gather = None;
                }
            }
        }
        self.gathering.regrow_timer -= dt;
        if self.gathering.regrow_timer <= 0.0 {
            self.gathering.regrow_timer = 1.0;
            self.update_regrow();
        }
    }

    /// Props whose regrow time has passed switch state (entering a map, every second).
    pub(super) fn update_regrow(&mut self) {
        let now = self.world.total_hours();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if e.kind != EntityKind::Prop {
                continue;
            }
            let Some(r) = self.project.db.prop(&e.def).and_then(|d| d.regrow.clone().filter(|r| d.state_index(&r.from) == Some(e.state))) else { continue };
            match e.prop.changed_at {
                // In that state since before its time was recorded: count from now.
                None => {
                    self.loaded.entities[i].prop.changed_at = Some(now);
                    self.persist(i);
                }
                Some(t) if now - t >= r.hours as f64 => {
                    self.set_prop_state(i, &r.to);
                }
                _ => {}
            }
        }
    }

    /// Progress bars over props being worked on, and the chips (world space).
    pub(super) fn draw_gather(&self) {
        let u = self.u();
        for (i, e) in self.loaded.entities.iter().enumerate() {
            let Some((hits, _)) = e.prop.gather else { continue };
            let Some(g) = self.gatherable(i) else { continue };
            let need = self.hits_needed(&g).max(1);
            // (Over what is drawn of it: a picture's top, or the top of a model's mesh on the screen.)
            let h = self.project.db.prop(&e.def).map_or(32.0, |d| match d.state_look(e.state).0.is_empty() {
                true => self.assets.prop_drawn_height(d, e.state, e.body.facing, e.body.turned, e.body.pos, self.ts()),
                false => self.assets.prop_height(&self.project.db, d, e.state, self.ts()),
            });
            let (w, x, y) = (24.0 * u / 2.0, e.body.pos.x - 12.0 * u / 2.0, e.body.pos.y - h - 6.0 * u / 2.0);
            self.upright(e.body.pos, || {
                draw_rectangle(x - 1.0, y - 1.0, w + 2.0, 5.0 * u / 2.0 + 2.0, Color::new(0.0, 0.0, 0.0, 0.7));
                draw_rectangle(x, y, w * hits as f32 / need as f32, 5.0 * u / 2.0, Color::new(1.0, 0.8, 0.3, 1.0));
            });
        }
        for c in &self.gathering.chips {
            let a = 1.0 - c.t / 0.5;
            self.upright(c.pos, || draw_rectangle(c.pos.x, c.pos.y, 2.0 * u / 2.0, 2.0 * u / 2.0, Color::new(c.color.r, c.color.g, c.color.b, a)));
        }
    }

    /// `status()`: props being worked on (`def:hits/needed`), then the hero's stroke playing now
    /// (`stroke:chop`).
    pub(super) fn gather_status(&self) -> Vec<String> {
        let stroke = self.gathering.stroke.as_ref().map(|s| format!("stroke:{}", s.clip));
        self.loaded
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let (hits, _) = e.prop.gather?;
                let g = self.gatherable(i)?;
                Some(format!("{}:{hits}/{}", e.def, self.hits_needed(&g)))
            })
            .chain(stroke)
            .collect()
    }

    /// `status()`: props not in their first state (`def:state@x,y`).
    pub(super) fn prop_states_status(&self) -> Vec<String> {
        let ts = self.ts();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Prop && e.active && e.state > 0)
            .filter_map(|e| {
                let d = self.project.db.prop(&e.def)?;
                Some(format!("{}:{}@{},{}", e.def, d.state_name(e.state), (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor()))
            })
            .collect()
    }

    /// Advances the clock by `hours` (counting days; automated play-throughs `settime +H`):
    /// regrowing props catch up at once.
    pub fn advance_time(&mut self, hours: f32) {
        let _in = self.put_in_place();
        self.world.advance_hours(hours);
        self.water_crops(hours);
        self.update_regrow();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_kind_chooses_its_stroke() {
        assert_eq!(stroke_clip("pickaxe"), Some("mine"));
        assert_eq!(stroke_clip("Pick"), Some("mine"));
        assert_eq!(stroke_clip("mining_hammer"), Some("mine"));
        assert_eq!(stroke_clip("axe"), Some("chop"));
        assert_eq!(stroke_clip("woodcutter_axe"), Some("chop"));
        assert_eq!(stroke_clip("hatchet"), Some("chop"));
        assert_eq!(stroke_clip("sickle"), None);
        assert_eq!(stroke_clip(""), None);
    }

    #[test]
    fn a_stroke_plays_its_clip_once_from_the_start() {
        use crate::render::character::Anim;
        let s = Stroke { clip: "chop", by: None, item: "axe".into(), t: 0.0, len: 1.2 };
        assert_eq!(s.anim(), Anim::Once("chop", 0));
        assert_eq!(Stroke { t: 0.6, ..s.clone() }.anim(), Anim::Once("chop", 500));
        assert_eq!(Stroke { t: 9.0, ..s.clone() }.anim(), Anim::Once("chop", 1000));
        assert_eq!(s.anim().name(), "chop");
        // Played once (not looping on the clock): the time is the way through the clip.
        assert_eq!(crate::render::model::anim_req(Anim::Once("mine", 250), 7.0), ("mine", 0.25, true));
    }
}
