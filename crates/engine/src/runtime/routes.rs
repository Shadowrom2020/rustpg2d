//! Move routes (`crate::routes`): who walks which steps, advanced every frame of the world's time (`Game::time_stands`); those the
//! running scene started go on under its dialogs too (`Game::scene_talks`). A walking step
//! sets one tile's straight move (`Body::move_target`) at a time and waits for it; unless the route
//! walks *through*, the tile ahead must be free (no solid ground, prop or character), else the
//! step is skipped (`skip_blocked`) or waits. Routes end when the map changes.

use std::cell::RefCell;
use std::collections::HashMap;

use gfx::prelude::*;

use super::occupancy::{OCC_CHAR, OCC_PROP};
use super::paperdoll::Anim;
use super::who::Who;
use super::Game;
use crate::entity::Facing;
use crate::events::runner::ActionCtx;
use crate::events::Action;
use crate::grid::{feet_spot, feet_tile};
use crate::routes::RouteStep;

/// Seconds a jump takes.
const JUMP_TIME: f32 = 0.45;

thread_local! {
    /// Clip names as the drawing wants them (`Anim::Extra` takes `&'static str`): each name made
    /// once.
    static CLIPS: RefCell<HashMap<String, &'static str>> = RefCell::new(HashMap::new());
}

pub(super) fn interned(clip: &str) -> &'static str {
    CLIPS.with(|c| *c.borrow_mut().entry(clip.to_string()).or_insert_with(|| Box::leak(clip.to_string().into_boxed_str())))
}

pub(super) struct RouteRun {
    who: Who,
    steps: Vec<RouteStep>,
    idx: usize,
    repeat: bool,
    skip_blocked: bool,
    /// The event waits for it.
    pub(super) waiting: bool,
    /// The running scene started it (until the scene is over): it goes on while the scene's lines are read.
    scene: bool,
    through: bool,
    /// Its usual speed (given back when the route ends).
    base_speed: f32,
    /// Tiles left of the current walking step (None = the step hasn't started).
    tiles_left: Option<u32>,
    /// Where the route sent it last: a walk to another place is an event's own (*Move*, *Walk to*).
    sent: Option<Vec2>,
    timer: f32,
    /// A jump in progress: from, to, seconds so far.
    jump: Option<(Vec2, Vec2, f32)>,
    /// An animation clip playing: name, seconds left.
    anim: Option<(&'static str, f32)>,
}

impl Game {
    /// Whether `who` is on its way to a tile it will reach (`RtEntity::walks`).
    fn route_walking(&self, who: Who) -> bool {
        self.loaded.entities.who(who).is_some_and(|e| e.walks() && e.body.move_target.is_some())
    }

    /// *Move route*: starts a route (replacing the walker's current one). Returns whether the
    /// event should wait for it.
    pub(super) fn start_route(&mut self, target: &str, owner: Option<u32>, steps: &[RouteStep], repeat: bool, skip_blocked: bool, wait: bool) -> bool {
        let Some(who) = self.who_named(target, owner) else {
            crate::say!(Routes, "Move route: no character '{target}' here");
            return false;
        };
        self.start_route_for(who, steps, repeat, skip_blocked, wait)
    }

    /// [`Game::start_route`] for walker `who` (the hero's or a member's hop over a gap).
    pub(super) fn start_route_for(&mut self, who: Who, steps: &[RouteStep], repeat: bool, skip_blocked: bool, wait: bool) -> bool {
        self.end_route(who);
        if steps.is_empty() {
            return false;
        }
        let base_speed = self.body_mut(who).map_or(70.0, |b| b.speed);
        // (A repeating route never ends: the event doesn't wait for it.)
        let waiting = wait && !repeat;
        self.events.routes.push(RouteRun { who, steps: steps.to_vec(), idx: 0, repeat, skip_blocked, waiting, scene: self.events.scene_acts, through: false, base_speed, tiles_left: None, sent: None, timer: 0.0, jump: None, anim: None });
        waiting
    }

    /// Ends a walker's route (its speed back to usual).
    fn end_route(&mut self, who: Who) {
        if let Some(k) = self.events.routes.iter().position(|r| r.who == who) {
            let r = self.events.routes.remove(k);
            if let Some(b) = self.body_mut(who) {
                b.speed = r.base_speed;
            }
        }
    }

    /// Whether an event waits for a route.
    pub(super) fn route_waiting(&self) -> bool {
        self.events.routes.iter().any(|r| r.waiting)
    }

    /// Whether `who`, walking to `target`, is on a route no event waits for: the event goes on meanwhile (`blocked`).
    pub(super) fn strolls(&self, who: Who, target: Vec2) -> bool {
        self.events.routes.iter().any(|r| r.who == who && !r.waiting && r.sent == Some(target))
    }

    /// Routes end with the map.
    pub(super) fn clear_routes(&mut self) {
        let who: Vec<Who> = self.events.routes.iter().map(|r| r.who).collect();
        for w in who {
            self.end_route(w);
        }
    }

    /// Whether tile `t` stops a walker (solid ground or decoration, a solid prop or character).
    fn route_blocked(&self, t: (i32, i32)) -> bool {
        self.tile_solid(t.0, t.1) || self.loaded.occupancy.has(t.0, t.1, OCC_PROP | OCC_CHAR)
    }

    /// Advances every route (`of_scene`: only those the running scene started, while one of its lines is read).
    /// The whole route, its waits, jumps and clips too, goes in the time its walker walks in ([`Game::update_entities`]):
    /// `dt`, the frame's; outside a running fight `wdt`, what its rounds give the world. An event holds the fight
    /// up: meanwhile the routes go on in the frame's time. While the rounds give nothing, who is in the air lands.
    pub(super) fn update_routes(&mut self, dt: f32, wdt: f32, of_scene: bool) {
        let mut k = 0;
        while k < self.events.routes.len() {
            let on_rounds = self.fight.is_some() && !self.events.runner.busy() && !self.fighting(self.events.routes[k].who.uid());
            let time = if on_rounds { wdt } else { dt };
            let goes_on = if of_scene && !self.events.routes[k].scene {
                true
            } else if time <= 0.0 {
                self.fly_jump(k, dt);
                true
            } else {
                self.advance_route(k, time)
            };
            if goes_on {
                k += 1;
            } else {
                let who = self.events.routes[k].who;
                self.end_route(who);
            }
        }
    }

    /// The routes while the world's time stands under a window of play (`Game::time_stands`): who is in the air lands, no
    /// route begins another step. (`but_scene`: the running scene's go on by themselves.)
    pub(super) fn land_jumps(&mut self, dt: f32, but_scene: bool) {
        for k in 0..self.events.routes.len() {
            if !(but_scene && self.events.routes[k].scene) {
                self.fly_jump(k, dt);
            }
        }
    }

    /// The scene is over: what it set walking is a route like any other.
    pub(super) fn scene_routes_over(&mut self) {
        for r in &mut self.events.routes {
            r.scene = false;
        }
    }

    /// Route `k`'s jump in the air, a frame on; false when there is none.
    fn fly_jump(&mut self, k: usize, dt: f32) -> bool {
        let who = self.events.routes[k].who;
        let Some((from, to, t)) = self.events.routes[k].jump else { return false };
        let t = t + dt;
        let done = t >= JUMP_TIME;
        let p = if done { to } else { from.lerp(to, t / JUMP_TIME) };
        if let Some(b) = self.body_mut(who) {
            b.pos = p;
        }
        if done {
            self.events.routes[k].jump = None;
            if let Some(i) = self.who_index(who) {
                self.occupy(i);
            }
            self.next_step(k);
        } else {
            self.events.routes[k].jump = Some((from, to, t));
        }
        true
    }

    /// One frame of route `k`; false when it is over (or its walker is gone).
    fn advance_route(&mut self, k: usize, dt: f32) -> bool {
        let ts = self.ts();
        let who = self.events.routes[k].who;
        let Some(pos) = self.body_mut(who).map(|b| b.pos) else { return false };
        // A clip plays on while the route goes on.
        if let Some((_, left)) = &mut self.events.routes[k].anim {
            *left -= dt;
            if *left <= 0.0 {
                self.events.routes[k].anim = None;
            }
        }
        if self.fly_jump(k, dt) {
            return true;
        }
        // Walking a tile: wait until it is there. (Only one that really moves: a character away
        // on its schedule or inactive never reaches its target, and its route would wait for
        // ever, holding the event that waits for it; as `blocked` counts walkers.)
        if self.route_walking(who) {
            return true;
        }
        let r = &self.events.routes[k];
        if r.idx >= r.steps.len() {
            if r.repeat {
                self.events.routes[k].idx = 0;
                return true;
            }
            return false;
        }
        let step = r.steps[r.idx].clone();
        let player = self.player().pos;
        match step {
            RouteStep::Move { .. } | RouteStep::Toward { .. } | RouteStep::Away { .. } => {
                let total = match step {
                    RouteStep::Move { tiles, .. } | RouteStep::Toward { tiles } | RouteStep::Away { tiles } => tiles,
                    _ => 0,
                };
                let left = *self.events.routes[k].tiles_left.get_or_insert(total);
                if left == 0 {
                    self.next_step(k);
                    return true;
                }
                let here = feet_tile(pos, ts);
                let dir = match step {
                    RouteStep::Move { dir, .. } => Some(dir),
                    _ => {
                        let pt = feet_tile(player, ts);
                        let (dx, dy) = (pt.0 - here.0, pt.1 - here.1);
                        let toward = if dx.abs() >= dy.abs() && dx != 0 {
                            Some(if dx > 0 { Facing::Right } else { Facing::Left })
                        } else if dy != 0 {
                            Some(if dy > 0 { Facing::Down } else { Facing::Up })
                        } else {
                            None
                        };
                        if matches!(step, RouteStep::Away { .. }) {
                            toward.map(opposite)
                        } else {
                            toward
                        }
                    }
                };
                let Some(dir) = dir.filter(|_| who != Who::HERO || !matches!(step, RouteStep::Toward { .. } | RouteStep::Away { .. })) else {
                    // Already there (or the player walking toward itself).
                    self.next_step(k);
                    return true;
                };
                let (fx, fy) = dir.dir();
                let next = (here.0 + fx as i32, here.1 + fy as i32);
                if let Some(b) = self.body_mut(who) {
                    b.facing = dir;
                }
                // (Or a thin wall on the way: the edge between the two tiles, `Occupancy::step_cut`.)
                if !self.events.routes[k].through && (self.route_blocked(next) || self.loaded.occupancy.step_cut(here, next)) {
                    if self.events.routes[k].skip_blocked {
                        self.next_step(k);
                    }
                    return true;
                }
                let to = Some(feet_spot(next, ts));
                if let Some(b) = self.body_mut(who) {
                    b.move_target = to;
                }
                self.events.routes[k].sent = to;
                self.events.routes[k].tiles_left = Some(left - 1);
            }
            RouteStep::Turn { dir } => {
                if let Some(b) = self.body_mut(who) {
                    b.facing = dir;
                }
                self.next_step(k);
            }
            RouteStep::TurnToPlayer => {
                let d = player - pos;
                if let (Some(f), Some(b)) = (Facing::from_vec(d.x, d.y), self.body_mut(who)) {
                    b.facing = f;
                }
                self.next_step(k);
            }
            RouteStep::TurnRandom => {
                let f = [Facing::Up, Facing::Down, Facing::Left, Facing::Right][rand::gen_range(0, 4)];
                if let Some(b) = self.body_mut(who) {
                    b.facing = f;
                }
                self.next_step(k);
            }
            RouteStep::Wait { seconds } => {
                self.events.routes[k].timer += dt;
                if self.events.routes[k].timer >= seconds {
                    self.next_step(k);
                }
            }
            RouteStep::Jump { dx, dy } => {
                let here = feet_tile(pos, ts);
                let land = (here.0 + dx, here.1 + dy);
                if (dx, dy) != (0, 0) && !self.events.routes[k].through && self.route_blocked(land) {
                    if self.events.routes[k].skip_blocked {
                        self.next_step(k);
                    }
                    return true;
                }
                if let (Some(f), Some(b)) = (Facing::from_vec(dx as f32, dy as f32), self.body_mut(who)) {
                    b.facing = f;
                }
                self.events.routes[k].jump = Some((pos, feet_spot(land, ts), 0.0));
            }
            RouteStep::Speed { speed } => {
                let s = self.events.routes[k].base_speed * speed.max(0.05);
                if let Some(b) = self.body_mut(who) {
                    b.speed = s;
                }
                self.next_step(k);
            }
            RouteStep::Anim { clip, seconds } => {
                self.events.routes[k].anim = Some((interned(&clip), seconds.max(0.05)));
                self.events.routes[k].timer += dt;
                if self.events.routes[k].timer >= seconds {
                    self.events.routes[k].anim = None;
                    self.next_step(k);
                }
            }
            RouteStep::Sound { sound } => {
                self.sound_from(&sound, pos);
                self.next_step(k);
            }
            RouteStep::Through { on } => {
                self.events.routes[k].through = on;
                self.next_step(k);
            }
            RouteStep::Script { function } => {
                self.events.runner.push(&[Action::RunScript { function }], &ActionCtx { owner: who.npc(), ..Default::default() });
                self.next_step(k);
            }
        }
        true
    }

    fn next_step(&mut self, k: usize) {
        let r = &mut self.events.routes[k];
        r.idx += 1;
        r.tiles_left = None;
        r.timer = 0.0;
    }

    /// The clip a route plays on a walker (overrides its animation).
    pub(super) fn route_anim(&self, who: Who) -> Option<Anim> {
        self.events.routes.iter().find(|r| r.who == who).and_then(|r| r.anim).map(|(clip, _)| Anim::Extra(clip, 0))
    }

    /// Whether a walker has a route running (on its way, in the air or about to jump).
    pub(super) fn route_running(&self, who: Who) -> bool {
        self.events.routes.iter().any(|r| r.who == who)
    }

    /// Whether a walker is in the air (a route's jump).
    pub(super) fn route_jumping(&self, who: Who) -> bool {
        self.events.routes.iter().any(|r| r.who == who && r.jump.is_some())
    }

    /// How high a jumping walker is drawn above its feet (pixels; 0 = on the ground).
    pub(super) fn route_hop(&self, who: Who) -> f32 {
        let Some((from, to, t)) = self.events.routes.iter().find(|r| r.who == who).and_then(|r| r.jump) else { return 0.0 };
        let k = (t / JUMP_TIME).clamp(0.0, 1.0);
        let height = 0.4 * self.ts() + from.distance(to) * 0.25;
        (std::f32::consts::PI * k).sin() * height
    }

    /// For `status()`: `who:step/steps[:summary]` (`player` or the character's name / uid).
    pub(super) fn routes_status(&self) -> Vec<String> {
        self.events.routes
            .iter()
            .map(|r| {
                let uid = r.who.uid();
                let who = self.loaded.entities.who(r.who).map(|e| &e.name).filter(|n| !n.is_empty()).map_or(uid.to_string(), |n| n.clone());
                let now = r.steps.get(r.idx).map_or("end".to_string(), |s| s.summary());
                format!("{who}:{}/{}:{now}{}", (r.idx + 1).min(r.steps.len()), r.steps.len(), if r.repeat { "+repeat" } else { "" })
            })
            .collect()
    }
}

fn opposite(f: Facing) -> Facing {
    match f {
        Facing::Up => Facing::Down,
        Facing::Down => Facing::Up,
        Facing::Left => Facing::Right,
        Facing::Right => Facing::Left,
    }
}
