//! Mouse controls: left click walks (or attacks an enemy), right click walks over and interacts.

use std::collections::VecDeque;

use gfx::prelude::*;

use super::{input, Game, RtEntity, Source};
use crate::entity::{EntityKind, Facing};
use crate::events::GameEvent;
use crate::path::{find_path_cut, find_path_cut_opt as find_path, Search, TilePos};

/// Upper bound on A* expansions per plan (keeps clicks cheap on 1024x1024 maps).
const MAX_NODES: usize = 40_000;
/// How often paths to moving targets are recomputed.
const REPATH_TIME: f32 = 0.5;
/// After the path ends next to a target that is still out of reach, walk straight at it
/// for at most this long (seconds) before giving up.
const APPROACH_TIME: f32 = 1.0;
/// Tiles walked straight at a gap before a running jump planned by a click: the 10-ft run-up.
const RUN_UP_TILES: i32 = 2;
/// Give up after this many re-plans in a row without making progress.
const MAX_STUCK_REPLANS: u8 = 3;
/// How far from the ground under the pointer a building's feet may be and it still be drawn
/// there (world pixels): about 600 around, its walls and roof rising up the screen.
const BUILDING_REACH: f32 = 800.0;
/// How far from the ground under the pointer something's feet may be and its picture be there
/// (tiles): the tallest props and figures.
const NEAR_TILES: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Goal {
    Walk(TilePos),
    /// Walk to the tile, then interact with zones there.
    InteractTile(TilePos),
    Interact(u32),
    Attack(u32),
    /// Walk to the tile, then talk to the character across the counter in front of it (a click
    /// on a counter's tile: [`Game::counter_tile_keeper`]).
    Across(u32, TilePos),
}

pub(super) struct Order {
    goal: Goal,
    pub(super) path: VecDeque<TilePos>,
    repath: f32,
    stuck: f32,
    last_pos: Vec2,
    /// Time spent walking straight at the target after the path ended.
    approach: f32,
    /// Re-plans in a row caused by being stuck.
    replans: u8,
    /// Talking to someone keeping a stall from its front, across it: being beside them on the
    /// way there doesn't start the talk.
    front: bool,
}

impl Order {
    fn new(goal: Goal, path: VecDeque<TilePos>, pos: Vec2) -> Self {
        Order { goal, path, repath: REPATH_TIME, stuck: 0.0, last_pos: pos, approach: 0.0, replans: 0, front: false }
    }
}

/// Mouse bookkeeping (hover display only shows while the mouse is in use).
#[derive(Default)]
pub(super) struct MouseState {
    /// Click-to-move / click-to-act order (of whoever is walked: `walking.rs`).
    pub(super) order: Option<Order>,
    /// Where the last click landed (marker, age).
    pub(super) click_marker: Option<(Vec2, f32)>,
    last: Vec2,
    idle: f32,
    /// What the last right-click was on: worked again while the button stays down (hold to repeat).
    hold: Option<u32>,
    /// The last frame gave the world the clicks ([`Game::handle_mouse`] ran: no window, menu, map
    /// screen or fight took them): only then the pointer marks what is under it.
    pub(super) world: bool,
    /// The frame before did (`world` is off until the world's part of this frame: a key read before it asks this one).
    pub(super) had_world: bool,
}

/// What [`Game::thing_under_pointer`] found: a placed character, prop or item.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointed {
    pub map: String,
    pub kind: EntityKind,
    pub def: String,
    /// Its name on the map ("" = none).
    pub name: String,
    /// Its number on the map (0: it was spawned in play and isn't on the map).
    pub uid: u32,
}

impl Game {
    /// Debug description of the current order.
    pub fn order_debug(&self) -> String {
        let _in = self.put_in_place();
        match &self.mouse.order {
            Some(o) => format!("{:?} path={} cd={:.2}", o.goal, o.path.len(), self.combat.cooldown),
            None => "none".into(),
        }
    }

    fn entity_tile(&self, e: &RtEntity) -> TilePos {
        self.tile_of(e.body.pos)
    }

    pub(super) fn mouse_world(&self) -> Vec2 {
        self.mouse_world_at(input::mouse_pos())
    }

    /// The world point under screen point `p`: on a deck (a pier, a bridge), the point of the
    /// deck whose top is seen there, not the ground behind it.
    pub(super) fn mouse_world_at(&self, p: Vec2) -> Vec2 {
        self.loaded.decks.seen_at(self.camera().screen_to_world(p))
    }

    /// The floor the pointer shows over ground point `p` (a point [`Game::mouse_world_at`] gave):
    /// on the face of a wall standing whole inside a building, the floor at the wall's foot in
    /// front of it (the room the view sees), not the floor of the room hidden behind it.
    pub(super) fn floor_seen(&self, p: Vec2) -> Vec2 {
        let walls = self.view.walls_standing.borrow();
        // (The wall drawn last there: the one nearest the viewer.)
        let Some(r) = walls.iter().filter(|(r, h)| crate::render::iso::covers(*r, *h, p)).map(|(r, _)| *r).max_by(|a, b| (a.right() + a.bottom()).total_cmp(&(b.right() + b.bottom()))) else { return p };
        foot_in_front(r, p)
    }

    /// Where ground point `p` shows on the screen, on a deck its top's place.
    pub(super) fn seen_on_screen(&self, p: Vec2) -> Vec2 {
        self.view().to_screen(p) - vec2(0.0, self.deck_px(p))
    }

    /// Picture-sized rect of an entity (what the player sees and clicks): a prop's picture as drawn
    /// ([`crate::render::Assets::prop_drawn_rect`]), an item's (at least 0.75 of a tile), a tile
    /// for a character.
    pub(super) fn entity_click_rect(&self, e: &RtEntity) -> Rect {
        let db = &self.project.db;
        let ts = self.ts();
        let size = match e.kind {
            // (A 3D prop: what its picture covers, not a box guessed from its hitbox.)
            EntityKind::Prop => match db.prop(&e.def) {
                Some(d) => return self.assets.prop_drawn_rect(d, e.state, e.body.facing, e.body.turned, self.drawn_feet(e), false, ts),
                None => None,
            },
            // (A corpse lies: wider than it is high.)
            EntityKind::Character if e.lying.corpse.is_some() => Some(vec2(ts * 1.25, ts * 0.75)),
            EntityKind::Character => None,
            EntityKind::Item => match db.item(&e.def) {
                Some(d) => return self.assets.item_rect(db, d, e.body.facing, e.body.pos, ts),
                None => None,
            },
        }
        .unwrap_or(vec2(ts, ts));
        Rect::new(e.body.pos.x - size.x / 2.0, e.body.pos.y - size.y, size.x, size.y)
    }

    /// Where an entity's picture-sized rect is on the screen (it stands upright at its feet).
    pub(super) fn entity_screen_rect(&self, e: &RtEntity) -> Rect {
        let v = self.view();
        let (u, r, feet) = (v.upright_scale(), self.entity_click_rect(e), self.drawn_feet(e));
        // (On a deck it stands on its top.)
        let s = v.to_screen(feet) - vec2(0.0, self.entity_lift(e) * crate::render::iso::HEIGHT * u);
        Rect::new(s.x + (r.x - feet.x) * u, s.y + (r.y - feet.y) * u, r.w * u, r.h * u)
    }

    /// Whether screen point `s` is on entity `e`'s picture as the pointer finds it: in its rect
    /// ([`Self::entity_screen_rect`]) and, for a prop, not below its footprint's near edges on the
    /// screen ([`upright_holds`]): the floor beside a tall thing (a stair, a wardrobe) whose
    /// picture's rectangle reaches over it is floor.
    pub(super) fn entity_screen_holds(&self, e: &RtEntity, s: Vec2) -> bool {
        let rect = self.entity_screen_rect(e);
        if !rect.contains(s) {
            return false;
        }
        if e.kind != EntityKind::Prop {
            return true;
        }
        let v = self.view();
        let lift = vec2(0.0, self.entity_lift(e) * crate::render::iso::HEIGHT * v.upright_scale());
        // (A model: on what its box covers on the screen, not the rectangle round it; a door's frame
        // and its open leaf apart, the floor seen through the open doorway being floor.)
        let def = self.project.db.prop(&e.def);
        let (u, feet) = (v.upright_scale(), self.drawn_feet(e));
        let q = feet + (s - (v.to_screen(feet) - lift)) / u;
        if let Some(on) = def.and_then(|d| self.assets.prop_pick_holds(d, e.state, e.body.facing, e.body.turned, feet, q)) {
            if !on || def.is_some_and(|d| d.door) {
                return on;
            }
        }
        let r = e.body.rect();
        let corners = [vec2(r.x, r.y), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())].map(|c| v.to_screen(c) - lift);
        upright_holds(&corners, s)
    }

    /// The entity whose picture is at the screen point over world point `p` (a point the mouse
    /// gave: the ground under the cursor), the nearest one when several overlap.
    pub(super) fn entity_under(&self, p: Vec2) -> Option<usize> {
        self.under(p, |_| true)
    }

    /// What a click at `p` uses, as [`Self::entity_under`] but only among what does something
    /// ([`Game::reacts`]): a table in front of a chest lets the chest be clicked, scenery alone
    /// is plain ground.
    pub(super) fn used_under(&self, p: Vec2) -> Option<usize> {
        self.under(p, |i| self.reacts(i))
    }

    /// What a click at `p` is for: what the pointer marks and a right-click walks to and uses. What
    /// does something under the pointer ([`Self::used_under`]); a counter stands for whoever keeps
    /// it, as E across it does: a counter prop for its keeper ([`Game::counter_keeper`]), a counter's
    /// tile (a solid decoration or tile, no prop) for the character E talks to across it
    /// ([`Game::talked_across`]), with the tile in front to talk from. Else a building's door drawn
    /// under the pointer ([`Self::building_under`]): its doorway, where its way in is.
    pub(super) fn pick(&self, p: Vec2) -> Option<Pick> {
        if let Some(i) = self.used_under(p) {
            let keeper = self.counter_prop(i).then(|| self.counter_keeper(i, 2)).flatten();
            return Some(Pick::Thing(keeper.unwrap_or(i), None));
        }
        if let Some(door) = self.building_under(p).and_then(|(_, hit)| hit.door) {
            return Some(Pick::Door(self.doorway(&door)));
        }
        let ts = self.ts();
        self.counter_tile_keeper(((p.x / ts).floor() as i32, (p.y / ts).floor() as i32)).map(|(i, front)| Pick::Thing(i, Some(front)))
    }

    /// The tile a click on a building's door walks to: the one just inside it (where the map's way
    /// in is: a portal on a doorway the collision leaves open), else, when that is solid, the one
    /// in front of it.
    fn doorway(&self, door: &crate::building::SeenDoor) -> TilePos {
        let ts = self.ts();
        let tile = |q: Vec2| ((q.x / ts).floor() as i32, (q.y / ts).floor() as i32);
        let inside = tile(door.at - door.out);
        if self.tile_solid(inside.0, inside.1) {
            tile(door.at + door.out)
        } else {
            inside
        }
    }

    /// The building drawn under screen point over ground point `p` (its walls and roof as the
    /// view shows them, the one nearest the viewer): its footprint in the drawing order and where
    /// the line of sight meets it, with the door there. Buildings see-through now (in front of
    /// the hero or a foe) hide nothing.
    pub(super) fn building_under(&self, p: Vec2) -> Option<(crate::render::iso::Footprint, crate::building::SightHit)> {
        use crate::render::iso::Footprint;
        let db = &self.project.db;
        let cover = self.view.cover.borrow();
        let mut best: Option<(Footprint, crate::building::SightHit)> = None;
        // (`flip`: a building placed mirrored is drawn with its width and depth swapped about its
        // middle: its walls, its door and its place in the drawing order are too.)
        let mut take = |prop: &crate::defs::PropDef, feet: Vec2, facing: Facing, flip: bool| {
            let Some(shape) = &prop.building else { return };
            let placed = crate::building::Placed { shape, hitbox: prop.hitbox, feet, facing };
            let Some(hit) = placed.sight_at(p, flip) else { return };
            if best.as_ref().is_none_or(|(_, b)| hit.z > b.z) {
                let [w, h] = prop.hitbox_facing(facing);
                let print = if flip {
                    let r = placed.footprint(true);
                    Footprint::at_feet(vec2(r.center().x, r.bottom()), r.w, r.h)
                } else {
                    Footprint::at_feet(feet, w, h)
                };
                best = Some((print.raised(prop.raised_by()), hit));
            }
        };
        let m = &self.loaded.map;
        for i in self.loaded.decor_index.near(p.x, p.y, 0.0, 0.0, BUILDING_REACH) {
            let d = &m.decor[i as usize];
            if d.layer != crate::decor::DecorLayer::Sorted || cover.contains_key(&(0, i as usize)) {
                continue;
            }
            if let Some(prop) = m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| p.building.is_some() && !p.flat) {
                take(prop, vec2(d.x as f32, d.y as f32), d.facing(), d.flip);
            }
        }
        for (i, e) in self.loaded.entities.iter().enumerate() {
            if e.active && e.kind == EntityKind::Prop && !cover.contains_key(&(1, i)) && e.body.pos.distance(p) < BUILDING_REACH {
                if let Some(prop) = db.prop(&e.def).filter(|p| p.building.is_some()) {
                    take(prop, e.body.pos, e.body.facing, false);
                }
            }
        }
        best
    }

    /// The footprint entity `i` is put in the drawing order by ([`crate::render::iso::order`]):
    /// a block's whole box, a big prop's hitbox, else the point of its feet (seated: just in front
    /// of the furniture); a roof alone raised over the walls under it.
    pub(super) fn entity_print(&self, i: usize) -> crate::render::iso::Footprint {
        use crate::render::iso::Footprint;
        let e = &self.loaded.entities[i];
        let feet = e.routine.npc_seat.as_ref().map_or(e.body.pos, |s| vec2(e.body.pos.x, s.prop_feet.y + 0.5));
        let prop = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten();
        let big = self.ts() * 1.25;
        let print = match prop.map(|d| (d, d.hitbox_facing(e.body.facing))) {
            Some((d, [w, h])) if d.block > 0.0 || w >= big || h >= big => Footprint::at_feet(feet, w, h),
            _ => Footprint::at_feet(feet, 0.0, 0.0),
        };
        print.raised(prop.map_or(0.0, |d| d.raised_by()))
    }

    /// The entity drawn under the screen point over ground point `p` that `take` keeps: among
    /// those whose picture is there ([`Self::entity_screen_rect`]), the one drawn last (in the
    /// isometric order: in front of the others); none drawn behind the building the pointer is on ([`Self::building_under`]):
    /// its walls and roof are what is seen there; none faded see-through over someone. (One faded only for someone to
    /// talk to behind it, a market stall, still counts where no character is under the pointer.)
    fn under(&self, p: Vec2, take: impl Fn(usize) -> bool) -> Option<usize> {
        let s = self.seen_on_screen(p);
        let wall = self.building_under(p).map(|(print, _)| print);
        let ts = self.ts();
        self.loaded
            .entities
            .iter()
            .enumerate()
            // (What stands far off isn't drawn here: its picture isn't worked out.)
            .filter(|(i, e)| (e.active || self.openable_corpse(*i)) && e.body.pos.distance(p) < ts * NEAR_TILES)
            // (Nor what is see-through now, faded over someone behind it (a front door over the
            // hero standing in its doorway): the floor seen through it is what the pointer is on.)
            .filter(|(i, e)| (self.entity_screen_holds(e, s) || self.lies_under(*i, s)) && take(*i) && !self.view.gone_with_walls.borrow().contains(i) && (!self.view.cover.borrow().contains_key(&(1, *i)) || self.view.cover_talkers.borrow().contains(&(1, *i))))
            .map(|(i, _)| (i, self.entity_print(i)))
            .filter(|(_, print)| wall.as_ref().is_none_or(|w| crate::render::iso::drawn_over(w, print)))
            .reduce(|a, b| {
                let person = |i: usize| self.loaded.entities[i].kind == EntityKind::Character;
                // (Who lies there, before the bed or the rug under them.)
                if person(a.0) != person(b.0) {
                    if let Some(i) = [a.0, b.0].into_iter().find(|&i| self.lies_under(i, s)) {
                        return if i == a.0 { a } else { b };
                    }
                }
                if let Some(i) = (person(a.0) && person(b.0)).then(|| self.nearer_figure(a.0, b.0, s)).flatten() {
                    return if i == a.0 { a } else { b };
                }
                let through = |a: usize, b: usize| self.view.cover_talkers.borrow().contains(&(1, a)) && self.loaded.entities[b].kind == EntityKind::Character;
                if through(a.0, b.0) || (!through(b.0, a.0) && crate::render::iso::drawn_over(&a.1, &b.1)) { b } else { a }
            })
            // Furniture in use: its user (clicking a bed talks to the sleeper).
            .map(|(i, _)| self.user_of(i).unwrap_or(i))
    }

    /// How surely screen point `s` is on character `i` as it was drawn last frame: 2 on the middle of the box round its
    /// pose, 1 on the box (its reach: an arm, a held weapon), 0 beside or above it. None when it wasn't drawn.
    fn on_figure(&self, i: usize, s: Vec2) -> Option<u8> {
        let (lo, hi) = crate::render::scene3d::drawn_figure(self.loaded.entities[i].body.pos)?.0;
        let v = self.view();
        let holds = |k: f32| {
            let (c, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0 * vec3(k, 1.0, k));
            let corners: Vec<Vec2> = (0..8)
                .map(|n| {
                    let p = c + half * vec3(if n & 1 == 0 { -1.0 } else { 1.0 }, if n & 2 == 0 { -1.0 } else { 1.0 }, if n & 4 == 0 { -1.0 } else { 1.0 });
                    v.above(vec2(p.x, p.z), p.y * crate::render::iso::HEIGHT)
                })
                .collect();
            crate::render::in_hull(&corners, s)
        };
        Some(if holds(0.5) { 2 } else { u8::from(holds(1.0)) })
    }

    /// Whether character `i` was drawn lying (in a bed, on the ground) and screen point `s` is on its body: its picture is
    /// beside the upright box others are found in.
    fn lies_under(&self, i: usize, s: Vec2) -> bool {
        let e = &self.loaded.entities[i];
        e.kind == EntityKind::Character && crate::render::scene3d::drawn_figure(e.body.pos).is_some_and(|(_, lying)| lying) && self.on_figure(i, s).is_some_and(|on| on > 0)
    }

    /// Which of two characters found under screen point `s` the pointer is really on (each is found in a tile-sized box,
    /// wider than most figures): a much smaller one (a cat at someone's feet), which can be clicked nowhere else; else
    /// the one whose figure is there; of two there on the same spot, who isn't of the party. None: the drawing order
    /// says it.
    fn nearer_figure(&self, a: usize, b: usize, s: Vec2) -> Option<usize> {
        let (on_a, on_b) = (self.on_figure(a, s)?, self.on_figure(b, s)?);
        let (v, e) = (self.view(), |i: usize| &self.loaded.entities[i]);
        let tall = |i: usize| self.character_frame_size(&e(i).person.appearance).1;
        let small = |i: usize, on: u8, other: usize| tall(i) < tall(other) * 0.7 && on > 0 && s.y >= v.above(e(i).body.pos, tall(i)).y;
        let guest = |i: usize, other: usize| e(i).companion.is_none() && e(other).companion.is_some() && e(i).body.pos.distance(e(other).body.pos) < self.ts() / 2.0;
        if small(a, on_a, b) || small(b, on_b, a) {
            return Some(if tall(a) < tall(b) { a } else { b });
        }
        if on_a != on_b {
            return Some(if on_a > on_b { a } else { b });
        }
        // (Above the small one's head: the tall one behind it.)
        if on_a > 0 && tall(a).min(tall(b)) < tall(a).max(tall(b)) * 0.7 {
            return Some(if tall(a) > tall(b) { a } else { b });
        }
        [(a, b), (b, a)].into_iter().find(|&(i, other)| guest(i, other)).map(|(i, _)| i)
    }

    /// What stands under the pointer on the map being played: for an editor showing the game,
    /// where a click on a character or a prop opens what it is.
    pub fn thing_under_pointer(&self) -> Option<Pointed> {
        let _in = self.put_in_place();
        let e = &self.loaded.entities[self.entity_under(self.mouse_world())?];
        Some(Pointed { map: self.loaded.map.name.clone(), kind: e.kind, def: e.def.clone(), name: e.name.clone(), uid: e.uid })
    }

    pub(super) fn uid_index(&self, uid: u32) -> Option<usize> {
        // (A corpse too: it is walked to and opened.)
        self.loaded.entities.iter().position(|e| e.uid == uid && (e.active || e.lying.corpse.is_some()))
    }

    /// Close enough for the walked one (the hero, or a member walked alone) to talk to / hit an entity (also from a
    /// diagonally adjacent tile).
    fn in_reach(&self, i: usize) -> bool {
        let ts = self.ts();
        let me = self.walked_body();
        let r = me.rect();
        let reach = Rect::new(r.x - ts * 0.45, r.y - ts * 0.45, r.w + ts * 0.9, r.h + ts * 0.9);
        let e = &self.loaded.entities[i];
        // (Someone lying in a bed or seated: beside the furniture is beside them.)
        let furniture = self.furniture_of(i).map(|f| self.loaded.entities[f].body.rect());
        let by_furniture = furniture.is_some_and(|f| reach.overlaps(&f) || me.pos.distance(me.pos.clamp(f.point(), f.point() + f.size())) <= ts);
        ((reach.overlaps(&e.body.rect()) || me.pos.distance(e.body.pos) <= ts * 1.5 || by_furniture) && !self.walled_off(i)) || self.across_counter(i)
    }

    /// Whether a path for talking to character `i` ends in front of the stall they keep, across
    /// it (the planner takes that spot whenever it can be reached).
    fn ends_in_front(&self, i: usize, path: &VecDeque<TilePos>) -> bool {
        let end = path.back().copied().unwrap_or_else(|| self.walked_tile());
        let t = self.entity_tile(&self.loaded.entities[i]);
        let (dx, dy) = (t.0 - end.0, t.1 - end.1);
        let mid = (end.0 + dx / 2, end.1 + dy / 2);
        self.keeps_counter(i) && ((dx.abs() == 2 && dy == 0) || (dy.abs() == 2 && dx == 0)) && self.counter_between(mid.0, mid.1)
    }

    fn face_towards(&mut self, p: Vec2) {
        let d = p - self.walked_body().pos;
        if let Some(f) = Facing::from_vec(d.x, d.y) {
            self.walked_body_mut().facing = f;
        }
    }

    /// Whether a straight shot (or a look) between two points is free of what stops shots:
    /// walls, tall props; low obstacles don't count ([`Game::blocks_shot`]). The tiles of the
    /// shooter and the target themselves don't count.
    pub(super) fn line_clear(&self, a: Vec2, b: Vec2) -> bool {
        let ts = self.ts();
        let (ta, tb) = (((a.x / ts).floor() as i32, (a.y / ts).floor() as i32), ((b.x / ts).floor() as i32, (b.y / ts).floor() as i32));
        // Every tile the line crosses between its ends (a grid walk, not pixel steps).
        crate::grid::line_tiles(a, b, ts).all(|t| t == ta || t == tb || !self.blocks_shot(t.0, t.1))
    }

    /// Plans a path for a goal (tiles occupied by solid entities are avoided).
    fn plan(&self, goal: Goal) -> Option<VecDeque<TilePos>> {
        let ignore = match goal {
            Goal::Interact(u) | Goal::Attack(u) | Goal::Across(u, _) => Some(u),
            _ => None,
        };
        // Round solid props and people, except the tiles of the target itself.
        use super::occupancy::{Occupancy, OCC_CHAR, OCC_PROP};
        let occ = &self.loaded.occupancy;
        let targets: Vec<TilePos> = ignore.and_then(|u| self.uid_index(u)).map(|i| Occupancy::covered(self.loaded.entities[i].body.rect(), self.ts()).collect()).unwrap_or_default();
        // (Round pits and ledges too, unless clicked into. Through the closed doors the hero opens
        // on the way: `Game::hero_doors`.)
        let doors: Vec<TilePos> = self.hero_doors().into_iter().flat_map(|(_, tiles)| tiles).collect();
        // (Flying: over chasms, never stopping over one: `chasms.rs`; the one walked, a member walked alone too.)
        let flier = self.walked_who();
        let fly = !self.loaded.chasms.is_empty() && self.who_flies(flier);
        // (Not over a chasm's tile the collision layer paints *Solid*: nobody crosses it.)
        let over = |x: i32, y: i32| fly && self.loaded.chasms.contains_key(&(x, y)) && self.loaded.map.collision_at(x as u32, y as u32) != crate::map::CollisionOverride::Solid;
        let blocked = |x: i32, y: i32| {
            (self.tile_solid(x, y) && !over(x, y)) || ((occ.has(x, y, OCC_CHAR | super::occupancy::OCC_DROP) || (occ.has(x, y, OCC_PROP) && !doors.contains(&(x, y)))) && !targets.contains(&(x, y)))
        };
        let blocked_goal = |x: i32, y: i32| blocked(x, y) || (fly && self.loaded.chasms.contains_key(&(x, y)));
        // (Not across a thin wall: the edge it stands on is cut, `Occupancy::step_cut`.)
        let cut = |a: TilePos, b: TilePos| occ.step_cut(a, b);
        let near = |a: TilePos, b: TilePos| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1 && !occ.step_cut(a, b);
        let start = self.walked_tile();
        // No way round: over a pit or a ledge's edge with a running jump, if the one walked can clear it.
        let over_gap = |t: TilePos, is_goal: &dyn Fn(TilePos) -> bool| self.plan_jump(start, t, is_goal, &blocked);
        let path = match goal {
            Goal::Across(_, f) => find_path(start, f, |p| p == f, blocked, cut, MAX_NODES),
            Goal::Walk(t) | Goal::InteractTile(t) => {
                let goal_ok = |p: TilePos| if blocked_goal(t.0, t.1) { near(p, t) && !blocked_goal(p.0, p.1) } else { p == t };
                find_path(start, t, goal_ok, blocked, cut, MAX_NODES).or_else(|| over_gap(t, &goal_ok))
            }
            Goal::Interact(uid) | Goal::Attack(uid) => {
                let i = self.uid_index(uid)?;
                let t = self.entity_tile(&self.loaded.entities[i]);
                // (Not on the far side of a wall from it: someone lying in a bed against a wall
                // has the tile beyond the wall beside their feet.)
                let ts = self.ts();
                let reaches = |p: TilePos| !self.walled_off_from(vec2((p.0 as f32 + 0.5) * ts, (p.1 as f32 + 0.5) * ts + self.walked_body().hitbox.y / 2.0), i);
                // Where it is: its tile, and someone lying in a bed or seated the furniture's
                // tiles too (beside the bed's head is beside them as much as beside its foot).
                let mut at = vec![t];
                if let Some(f) = self.furniture_of(i) {
                    at.extend(Occupancy::covered(self.loaded.entities[f].body.rect(), ts).filter(|q| *q != t));
                }
                let next_to = |p: TilePos, diagonal: bool| !at.contains(&p) && at.iter().any(|q| if diagonal { near(p, *q) } else { (p.0 - q.0).abs() + (p.1 - q.1).abs() == 1 && !occ.step_cut(p, *q) });
                // Prefer standing straight next to the target (facing it); diagonal as a fallback.
                let beside = |p: TilePos| next_to(p, false) && reaches(p);
                let (path, tried_all) = match find_path_cut(start, t, beside, blocked, cut, MAX_NODES) {
                    Search::Found(p) => (Some(p), true),
                    // Beside it is taken: diagonal then. Out of budget: another search won't help.
                    Search::NoRoute => (find_path(start, t, |p| next_to(p, true) && reaches(p), blocked, cut, MAX_NODES), true),
                    Search::OutOfBudget => (None, false),
                };
                // Characters behind a counter: stand in front of it (two tiles away, a solid
                // tile or prop in between, e.g. a market stall) and talk across — unless walking
                // round to them is shorter. Someone keeping a stall is always talked to across
                // it, from the front (not from beside them in the back).
                let counter = |p: TilePos| {
                    let (dx, dy) = (t.0 - p.0, t.1 - p.1);
                    let mid = (p.0 + dx / 2, p.1 + dy / 2);
                    ((dx.abs() == 2 && dy == 0) || (dy.abs() == 2 && dx == 0)) && self.counter_between(mid.0, mid.1)
                };
                let talk = tried_all && matches!(goal, Goal::Interact(_)) && self.loaded.entities[i].kind == EntityKind::Character;
                let across = if talk { find_path(start, t, counter, blocked, cut, MAX_NODES) } else { None };
                let keeper = talk && self.keeps_counter(i);
                match (path, across) {
                    (_, Some(c)) if keeper => Some(c),
                    (Some(p), Some(c)) => Some(if c.len() <= p.len() { c } else { p }),
                    (None, None) if tried_all => over_gap(t, &|p: TilePos| near(p, t) && p != t),
                    (p, c) => p.or(c),
                }
            }
        };
        path.map(VecDeque::from)
    }

    /// [`Self::plan`] for a walk under way: when there is no way any more, the hero says so
    /// ("Can't get there.") and the order ends.
    fn plan_or_say(&mut self, goal: Goal) -> Option<VecDeque<TilePos>> {
        let path = self.plan(goal);
        if path.is_none() {
            self.ui.toast("Can't get there.".into());
        }
        path
    }

    /// A path over a pit or a ledge's edge (a *Drop* zone) when walking can't get there: to two
    /// tiles straight before the gap's edge (the run-up: [`RUN_UP_TILES`]), on to the edge, the tile past
    /// it, then on to the goal. Only gaps the one walked clears with a running jump (STR feet, three
    /// times with *Jump*), or without room for the run-up with a standing one (half as far); stepping into the gap from the edge makes the jump (`movement.rs`).
    fn plan_jump(&self, start: TilePos, target: TilePos, is_goal: &dyn Fn(TilePos) -> bool, blocked: &dyn Fn(i32, i32) -> bool) -> Option<Vec<TilePos>> {
        use super::occupancy::OCC_DROP;
        let occ = &self.loaded.occupancy;
        let cut = |a: TilePos, b: TilePos| occ.step_cut(a, b);
        let is_drop = |t: TilePos| occ.has(t.0, t.1, OCC_DROP);
        let who = self.walked_who();
        let times = self.who_jump_times(who);
        let reach_ft = |run_up: bool| (super::movement::long_jump_ft(self.who_jump_score(who), run_up) as f32 * times) as u32;
        // Where the hero can walk (breadth first, as far as clicks look): tile -> steps.
        let mut dist: std::collections::HashMap<TilePos, u32> = std::collections::HashMap::from([(start, 0)]);
        let mut queue = VecDeque::from([start]);
        while let Some(t) = queue.pop_front() {
            if dist.len() > MAX_NODES {
                break;
            }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (t.0 + d.0, t.1 + d.1);
                if !blocked(n.0, n.1) && !cut(t, n) && !dist.contains_key(&n) {
                    dist.insert(n, dist[&t] + 1);
                    queue.push_back(n);
                }
            }
        }
        // The jumps from there: the edge, its run-up, the landing past the gap.
        let mut jumps: Vec<(u32, TilePos, TilePos, TilePos)> = Vec::new();
        for (&edge, &steps) in &dist {
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let first = (edge.0 + d.0, edge.1 + d.1);
                if !is_drop(first) || self.tile_solid(first.0, first.1) || cut(edge, first) {
                    continue;
                }
                let (gap, land) = super::movement::gap_along(first, d, 8, is_drop);
                // (Nothing thin across the jump: each step of it from the edge to the landing.)
                let over_wall = (0..=gap).any(|k| cut((edge.0 + d.0 * k, edge.1 + d.1 * k), (edge.0 + d.0 * (k + 1), edge.1 + d.1 * (k + 1))));
                if over_wall || blocked(land.0, land.1) || !self.loaded.map.in_bounds(land.0, land.1) {
                    continue;
                }
                let run_up = (1..=RUN_UP_TILES).all(|k| dist.contains_key(&(edge.0 - d.0 * k, edge.1 - d.1 * k)) && !cut((edge.0 - d.0 * k, edge.1 - d.1 * k), (edge.0 - d.0 * (k - 1), edge.1 - d.1 * (k - 1))));
                if gap as u32 * 5 > reach_ft(run_up) {
                    continue;
                }
                let run = if run_up { (edge.0 - d.0 * RUN_UP_TILES, edge.1 - d.1 * RUN_UP_TILES) } else { edge };
                let guess = steps + gap as u32 + ((land.0 - target.0).abs().max((land.1 - target.1).abs())) as u32;
                jumps.push((guess, run, edge, land));
            }
        }
        jumps.sort();
        for (_, run, edge, land) in jumps.into_iter().take(6) {
            let Some(after) = find_path(land, target, is_goal, blocked, cut, MAX_NODES) else { continue };
            let mut path = if run == start { Vec::new() } else { find_path(start, run, |p| p == run, blocked, cut, MAX_NODES)? };
            let d = ((edge.0 - run.0).signum(), (edge.1 - run.1).signum());
            path.extend((1..=if run == edge { 0 } else { RUN_UP_TILES }).map(|k| (run.0 + d.0 * k, run.1 + d.1 * k)));
            path.push(land);
            path.extend(after);
            return Some(path);
        }
        None
    }

    /// A jump over a chasm to `target` (outside a fight): the walk to the chasm's edge (straight
    /// at it the last two tiles when it can, the 10-ft run-up), the gap straight across along a row
    /// or a column, the landing on ground past it, a walk on from there to `target`. The jump the
    /// hero clears is offered ([`LeapPlan::Leap`]: the path to the edge, the leap, the gap's feet);
    /// a gap too wide is [`LeapPlan::TooFar`] (the long jump: STR feet with the run-up, half without,
    /// three times with *Jump*).
    pub(super) fn plan_leap(&self, target: TilePos) -> LeapPlan {
        use super::occupancy::{OCC_CHAR, OCC_DROP, OCC_PROP};
        let occ = &self.loaded.occupancy;
        let doors: Vec<TilePos> = self.hero_doors().into_iter().flat_map(|(_, tiles)| tiles).collect();
        let blocked = |x: i32, y: i32| self.tile_solid(x, y) || occ.has(x, y, OCC_CHAR | OCC_DROP) || (occ.has(x, y, OCC_PROP) && !doors.contains(&(x, y)));
        let cut = |a: TilePos, b: TilePos| occ.step_cut(a, b);
        let is_gap = |t: TilePos| self.chasm_at(t).is_some();
        if blocked(target.0, target.1) || is_gap(target) {
            return LeapPlan::None;
        }
        let start = self.walked_tile();
        // (By the Strength of the one walked: a member walked alone jumps by its own.)
        let who = self.walked_who();
        let times = self.who_jump_times(who);
        let strength = self.who_jump_score(who);
        let reach = |run_up: bool| (super::movement::long_jump_ft(strength, run_up) as f32 * times) as u32;
        // Where the hero can walk: tile -> steps.
        let mut dist: std::collections::HashMap<TilePos, u32> = std::collections::HashMap::from([(start, 0)]);
        let mut queue = VecDeque::from([start]);
        while let Some(t) = queue.pop_front() {
            if dist.len() > MAX_NODES {
                break;
            }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (t.0 + d.0, t.1 + d.1);
                if !blocked(n.0, n.1) && !cut(t, n) && !dist.contains_key(&n) {
                    dist.insert(n, dist[&t] + 1);
                    queue.push_back(n);
                }
            }
        }
        // The jumps from there: the edge, the gap's tiles straight on, the landing.
        let mut jumps: Vec<(u32, TilePos, TilePos, u32, bool)> = Vec::new();
        for (&edge, &steps) in &dist {
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let first = (edge.0 + d.0, edge.1 + d.1);
                if !is_gap(first) || cut(edge, first) {
                    continue;
                }
                let (gap, land) = super::movement::gap_along(first, d, 12, is_gap);
                let over_wall = (0..=gap).any(|k| cut((edge.0 + d.0 * k, edge.1 + d.1 * k), (edge.0 + d.0 * (k + 1), edge.1 + d.1 * (k + 1))));
                if over_wall || is_gap(land) || blocked(land.0, land.1) || !self.loaded.map.in_bounds(land.0, land.1) {
                    continue;
                }
                let run_up = (1..=2).all(|k| dist.contains_key(&(edge.0 - d.0 * k, edge.1 - d.1 * k)) && !cut((edge.0 - d.0 * k, edge.1 - d.1 * k), (edge.0 - d.0 * (k - 1), edge.1 - d.1 * (k - 1))));
                let guess = steps + gap as u32 + ((land.0 - target.0).abs().max((land.1 - target.1).abs())) as u32;
                jumps.push((guess, edge, land, gap as u32 * crate::srd::combat::FEET_PER_TILE, run_up));
            }
        }
        jumps.sort();
        let mut too_far = false;
        // (The shortest whole way of the eight likeliest: the walk on from a landing may be long.)
        let mut best: Option<(Vec<TilePos>, super::chasms::Leap, u32, usize)> = None;
        for (_, edge, land, feet, run_up) in jumps.into_iter().take(8) {
            let after = if land == target {
                0
            } else {
                match find_path(land, target, |p| p == target, blocked, cut, MAX_NODES) {
                    Some(p) => p.len(),
                    None => continue,
                }
            };
            if !super::chasms::within_jump(feet, reach(run_up)) {
                too_far = true;
                continue;
            }
            // The walk to the edge: by its run-up when it has one.
            let d = ((land.0 - edge.0).signum(), (land.1 - edge.1).signum());
            let path = if run_up {
                let run = (edge.0 - d.0 * 2, edge.1 - d.1 * 2);
                let Some(mut p) = (if run == start { Some(Vec::new()) } else { find_path(start, run, |p| p == run, blocked, cut, MAX_NODES) }) else { continue };
                p.extend([(edge.0 - d.0, edge.1 - d.1), edge]);
                p
            } else if edge == start {
                Vec::new()
            } else {
                let Some(p) = find_path(start, edge, |p| p == edge, blocked, cut, MAX_NODES) else { continue };
                p
            };
            let total = path.len() + (feet / crate::srd::combat::FEET_PER_TILE) as usize + 1 + after;
            if best.as_ref().is_none_or(|b| total < b.3) {
                best = Some((path, super::chasms::Leap { edge, land, goal: target, jumped: false }, feet, total));
            }
        }
        if let Some((path, leap, feet, total)) = best {
            LeapPlan::Leap(path, leap, feet, total)
        } else if too_far {
            LeapPlan::TooFar
        } else {
            LeapPlan::None
        }
    }

    /// The hero sets off on a leap: the walk to the edge (the jump follows there, `chasms.rs`).
    pub(super) fn start_leap(&mut self, path: Vec<TilePos>, leap: super::chasms::Leap) {
        self.mouse.order = Some(Order::new(Goal::Walk(leap.edge), VecDeque::from(path), self.walked_body().pos));
        self.chasms.leap = Some(leap);
    }

    /// The hero walks to tile `t` (a click's walk, said when there is no way).
    pub(super) fn hero_walk_to(&mut self, t: TilePos) {
        if let Some(path) = self.plan_or_say(Goal::Walk(t)) {
            self.mouse.order = Some(Order::new(Goal::Walk(t), path, self.walked_body().pos));
        }
    }

    /// A part of the HUD was drawn at `r` (screen, the interface's points): the pointer there is
    /// the HUD's ([`Self::hud_has_pointer`]). Each part says it with what it really drew.
    pub(super) fn hud_part(&self, r: Rect) {
        if r.w > 0.0 && r.h > 0.0 {
            self.hud.parts.borrow_mut().push(r);
        }
    }

    /// A line of the HUD's text drawn at (`x`, baseline `y`), `d` as drawing it answered.
    pub(super) fn hud_text(&self, x: f32, y: f32, d: TextDimensions) {
        self.hud_part(Rect::new(x, y - d.offset_y, d.width, d.height));
    }

    /// Whether the pointer is over a part of the HUD drawn last frame (the hero's panel, the
    /// companions' rows, the clock, the plugins' and scripts' elements (a minimap), the shown
    /// timers, the action bar and the buttons beside it, a fight's order, log and bar, toasts,
    /// captions): it frames nothing in the world there, and its clicks and right-clicks don't
    /// reach the world (no walk, no use, no attack, no fight cursor).
    pub(super) fn hud_has_pointer(&self) -> bool {
        self.hud_at(input::mouse_pos())
    }

    /// Whether screen point `p` is on a part of the HUD drawn last frame.
    pub(super) fn hud_at(&self, p: Vec2) -> bool {
        self.hud.parts.borrow().iter().any(|r| r.contains(p))
    }

    /// Mouse clicks in the world. Called every frame while gameplay accepts input.
    pub(super) fn handle_mouse(&mut self) {
        self.mouse.world = true;
        let m = input::mouse_pos();
        if m.distance(self.mouse.last) > 0.5 {
            self.mouse.idle = 0.0;
        } else {
            self.mouse.idle += get_frame_time();
        }
        self.mouse.last = m;
        let (left, right) = (input::mouse_pressed(MouseButton::Left), input::mouse_pressed(MouseButton::Right));
        if (!left && !right) || self.hud_has_pointer() {
            return;
        }
        self.mouse.idle = 0.0;
        // (At the bottom of a chasm a click offers climbing out: nothing else can be done there.)
        if self.world.place.in_chasm.is_some() {
            self.offer_climb();
            return;
        }
        let w = self.mouse_world();
        let ts = self.ts();
        let floor = self.floor_seen(w);
        let tile = ((floor.x / ts).floor() as i32, (floor.y / ts).floor() as i32);
        if !self.loaded.map.in_bounds(tile.0, tile.1) {
            return;
        }
        let goal = match self.pick(w) {
            Some(Pick::Thing(i, _)) if self.loaded.entities[i].hostile && self.loaded.entities[i].max_hp > 0 => Goal::Attack(self.loaded.entities[i].uid),
            // A counter's tile with someone keeping it: to the tile in front, then talk across it.
            Some(Pick::Thing(i, Some(front))) if right => Goal::Across(self.loaded.entities[i].uid, front),
            // A counter (a market stall) with someone keeping it: talk to them, across it.
            Some(Pick::Thing(i, None)) if right => Goal::Interact(self.loaded.entities[i].uid),
            // A building's door: into its doorway (where its way in is).
            Some(Pick::Door(t)) if right => Goal::InteractTile(t),
            Some(Pick::Door(t)) => Goal::Walk(t),
            None if right => Goal::InteractTile(tile),
            _ => Goal::Walk(tile),
        };
        self.mouse.click_marker = Some((floor, 0.0));
        // Already next to the target: no path needed. Someone keeping a stall: only from its
        // front, when that can be reached (else from wherever the hero can talk to them).
        let front = match goal {
            Goal::Interact(u) => self.uid_index(u).filter(|&i| self.keeps_counter(i) && !self.across_counter(i)).and_then(|i| self.plan(goal).filter(|p| self.ends_in_front(i, p)).map(|p| (i, p))),
            _ => None,
        };
        let ready = match goal {
            Goal::Interact(u) => front.is_none() && self.uid_index(u).is_some_and(|i| self.in_reach(i)),
            Goal::Across(u, f) => self.walked_tile() == f && self.uid_index(u).is_some_and(|i| self.across_counter(i)),
            Goal::Attack(u) => self.uid_index(u).is_some_and(|i| self.starts_fight_with(i)),
            _ => false,
        };
        if right {
            self.mouse.hold = match goal {
                Goal::Interact(u) | Goal::Across(u, _) => Some(u),
                _ => None,
            };
        }
        let to_front = front.is_some();
        let path = if ready { Some(VecDeque::new()) } else { front.map(|(_, p)| p).or_else(|| self.plan(goal)) };
        // A chasm in the way: a jump across offered when no walk gets there, or a much longer one
        // (`chasms.rs`); walking never jumps by itself.
        self.chasms.leap = None;
        if let (Goal::Walk(t) | Goal::InteractTile(t), false) = (goal, self.loaded.chasms.is_empty()) {
            let walked = path.as_ref().map(VecDeque::len);
            // (The one walked jumps: a member walked alone by its own Strength.)
            let who = self.walked_who();
            if walked.is_none_or(|w| w > 2) && !self.who_flies(who) {
                match self.plan_leap(t) {
                    LeapPlan::Leap(path, leap, feet, total) if super::chasms::jump_worth_it(walked, total) => {
                        self.mouse.order = None;
                        self.open_chasm_menu(super::chasms::Offer::Leap { path, leap, feet });
                        return;
                    }
                    LeapPlan::TooFar if walked.is_none() => {
                        self.mouse.order = None;
                        self.ui.toast(crate::lang::tr_ui("Too far to jump.").into_owned());
                        return;
                    }
                    _ => {}
                }
            }
        }
        match path {
            Some(path) => {
                self.mouse.order = Some(Order { front: to_front, ..Order::new(goal, path, self.walked_body().pos) })
            }
            None => {
                // Ranged attacks don't need a path if the target is within range.
                if matches!(goal, Goal::Attack(_)) && self.current_weapon().is_some_and(|w| w.ranged.is_some()) {
                    self.mouse.order = Some(Order::new(goal, VecDeque::new(), self.walked_body().pos));
                } else {
                    self.mouse.order = None;
                    self.ui.toast("Can't get there.".into());
                }
            }
        }
    }

    /// The walked one goes to entity `uid` and uses it, as after a right-click on it. False: there is no way.
    pub(super) fn order_interact(&mut self, uid: u32) -> bool {
        let goal = Goal::Interact(uid);
        let ready = self.uid_index(uid).is_some_and(|i| self.in_reach(i));
        let path = if ready { Some(VecDeque::new()) } else { self.plan(goal) };
        let Some(path) = path else { return false };
        self.mouse.order = Some(Order::new(goal, path, self.walked_body().pos));
        true
    }

    /// What a click on the pointer's place would be for, while the pointer is in use: the thing there.
    pub(super) fn pointed_thing(&self) -> Option<usize> {
        // (Keys are read before the world takes this frame's clicks: whether it had the last ones.)
        if self.mouse.idle > 3.0 || !self.mouse.had_world || self.modal() || self.hud_has_pointer() {
            return None;
        }
        match self.pick(self.mouse_world()) {
            Some(Pick::Thing(i, _)) => Some(i),
            _ => None,
        }
    }

    /// The one who walks goes up to `uid`, a foe now, and strikes; at once when near enough and in sight.
    pub(super) fn go_and_strike(&mut self, uid: u32) {
        let near = self.uid_index(uid).is_some_and(|i| self.starts_fight_with(i));
        let goal = Goal::Attack(uid);
        let path = if near { Some(VecDeque::new()) } else { self.plan(goal) };
        let Some(path) = path else { return };
        self.mouse.order = Some(Order::new(goal, path, self.walked_body().pos));
    }

    /// Options › Accessibility › Hold to repeat: the right mouse button held on a tree or a rock
    /// keeps working it once the player stands there (like holding E).
    pub(super) fn mouse_hold_repeat(&mut self, dt: f32) {
        if !input::mouse_down(MouseButton::Right) {
            self.mouse.hold = None;
            return;
        }
        if !self.settings.hold_repeat || self.mouse.order.is_some() || self.ui.dialog_open() {
            return;
        }
        let Some(i) = self.mouse.hold.and_then(|u| self.uid_index(u)) else { return };
        if self.gatherable(i).is_none() || !self.in_reach(i) {
            return;
        }
        self.combat.hold_e -= dt;
        if self.combat.hold_e <= 0.0 {
            self.combat.hold_e = super::HOLD_REPEAT;
            let p = self.loaded.entities[i].body.pos;
            self.face_towards(p);
            self.interact_entity(i);
        }
    }

    /// Advances the current order; returns the direction to walk this frame.
    pub(super) fn steer_order(&mut self, dt: f32) -> Vec2 {
        let Some(mut order) = self.mouse.order.take() else { return Vec2::ZERO };
        let dir = self.steer(&mut order, dt);
        if let Some(dir) = dir {
            // (The strike that started a fight ends the order: `start_combat`.)
            if self.mouse.order.is_none() && self.fight.is_none() {
                self.mouse.order = Some(order);
            }
            dir
        } else {
            Vec2::ZERO
        }
    }

    /// Returns `None` when the order is finished or cancelled.
    fn steer(&mut self, order: &mut Order, dt: f32) -> Option<Vec2> {
        let ts = self.ts();
        match order.goal {
            Goal::Interact(uid) => {
                let i = self.uid_index(uid)?;
                if self.in_reach(i) && (!order.front || self.across_counter(i)) {
                    let p = self.loaded.entities[i].body.pos;
                    self.face_towards(p);
                    // A counter that does nothing itself (a market stall): talk to whoever
                    // stands behind it.
                    let i = if self.counter_prop(i) { self.behind_counter(i).unwrap_or(i) } else { i };
                    self.interact_entity(i);
                    self.combat.hold_e = super::HOLD_REPEAT;
                    return None;
                }
            }
            Goal::Across(uid, f) => {
                let i = self.uid_index(uid)?;
                if self.walked_tile() == f && self.across_counter(i) {
                    let p = self.loaded.entities[i].body.pos;
                    self.face_towards(p);
                    self.interact_entity(i);
                    self.combat.hold_e = super::HOLD_REPEAT;
                    return None;
                }
            }
            Goal::Attack(uid) => {
                let i = self.uid_index(uid)?;
                if self.loaded.entities[i].max_hp <= 0 {
                    return None;
                }
                let e = &self.loaded.entities[i];
                let target = e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0);
                let can_hit = self.starts_fight_with(i);
                if can_hit {
                    self.face_towards(target + vec2(0.0, e.body.hitbox.y / 2.0));
                    // (A member walked alone starts the fight from where everyone stands; the hero strikes first.)
                    if self.walked().is_some() {
                        self.walked_body_mut().moving = false;
                        self.start_combat(true, true);
                        return None;
                    }
                    if self.combat.cooldown <= 0.0 {
                        self.attack_at(Some(target));
                    }
                    order.path.clear();
                    self.player_mut().moving = false;
                    return Some(Vec2::ZERO);
                }
            }
            _ => {}
        }

        // Moving targets: refresh the path now and then.
        let entity_goal = matches!(order.goal, Goal::Interact(_) | Goal::Attack(_));
        order.repath -= dt;
        if entity_goal && (order.repath <= 0.0 || order.path.is_empty()) {
            order.repath = REPATH_TIME;
            // (No way any more, someone stepped into it: said, not ended in silence.)
            order.path = self.plan_or_say(order.goal)?;
        }

        // Stuck (e.g. an NPC walked into the way): plan again, give up if impossible. "Hardly
        // moved" is a tenth of a normal step, whatever the frame rate.
        let (me, speed) = (self.walked_body().pos, self.walked_speed());
        if me.distance(order.last_pos) < speed * dt * 0.1 {
            order.stuck += dt;
        } else {
            order.stuck = 0.0;
            order.replans = 0;
        }
        order.last_pos = me;
        if order.stuck > 0.4 {
            order.stuck = 0.0;
            order.replans += 1;
            if order.replans >= MAX_STUCK_REPLANS {
                self.ui.toast("Can't get there.".into());
                return None;
            }
            order.path = self.plan_or_say(order.goal)?;
        }

        // Follow the path. A waypoint is reached within a step's length (at a coarse frame step
        // the hero would else step past it and back for ever).
        let reach = (speed * dt).max(1.5);
        let hitbox = self.walked_body().hitbox;
        while let Some(&next) = order.path.front() {
            // (Off the thin walls along its sides: `Game::clear_of_walls`.)
            let wp = self.clear_of_walls(next, vec2((next.0 as f32 + 0.5) * ts, (next.1 as f32 + 0.5) * ts + hitbox.y / 2.0), hitbox);
            let d = wp - self.walked_body().pos;
            if d.length() < reach {
                order.path.pop_front();
                continue;
            }
            // A closed door on the way opens as the hero comes to it.
            self.hero_open_door(next);
            return Some(d.normalize());
        }
        match order.goal {
            Goal::Walk(_) => None,
            // There, and the keeper went: whoever can still be reached is talked to, else nothing.
            Goal::Across(uid, _) => {
                let i = self.uid_index(uid)?;
                if self.in_reach(i) {
                    let p = self.loaded.entities[i].body.pos;
                    self.face_towards(p);
                    self.interact_entity(i);
                }
                None
            }
            Goal::InteractTile(t) => {
                // (Stopped beside the tile clicked, something standing on it: turned to it, so what
                // is used is what was clicked, not what happens to be in front, the front door.)
                if self.walked_tile() != t {
                    self.face_towards(vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts + self.walked_body().hitbox.y / 2.0));
                }
                for uid in self.events.zones_inside.clone() {
                    self.fire(GameEvent::Interact, Source::Zone(uid));
                }
                // (Only what stands on the tile clicked: a right-click on open floor beside a pew
                // walks there, it doesn't sit down on the pew the hero happens to face.)
                let on_tile = |i: usize| {
                    let r = self.loaded.entities[i].body.rect();
                    r.x < (t.0 + 1) as f32 * ts - 0.01 && r.right() > t.0 as f32 * ts + 0.01 && r.y < (t.1 + 1) as f32 * ts - 0.01 && r.bottom() > t.1 as f32 * ts + 0.01
                };
                if let Some(i) = self.front_used().filter(|_| self.facing_entity_near().is_none_or(on_tile)) {
                    self.interact_entity(i);
                }
                None
            }
            // The path ended on a tile next to the target, but the target is still out of
            // reach (e.g. standing at the far edge of that tile, or the target is not centred
            // on its tile): walk straight at it for the last bit.
            Goal::Interact(uid) | Goal::Attack(uid) => {
                let i = self.uid_index(uid)?;
                order.approach += dt;
                if order.approach > APPROACH_TIME {
                    self.ui.toast("Can't reach that.".into());
                    return None;
                }
                let d = self.loaded.entities[i].body.pos - self.walked_body().pos;
                Some(d.normalize_or_zero())
            }
        }
    }

    /// Planned path, click marker and the tile under the pointer (world space). What the pointer
    /// is on is outlined instead ([`Self::outline_target`], drawn by the scene).
    pub(super) fn draw_mouse_world(&self) {
        // (A cut-scene shows the world without the pointer's marks.)
        if self.cutscene_active() {
            return;
        }
        let (ts, u) = (self.ts(), self.u());
        if let Some(o) = &self.mouse.order {
            for p in &o.path {
                // (On a pier or a bridge, on its top.)
                let r = self.on_deck(Rect::new((p.0 as f32 + 0.5) * ts - u, (p.1 as f32 + 0.5) * ts - u, 2.0 * u, 2.0 * u));
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, 0.5));
            }
        }
        if let Some((p, age)) = self.mouse.click_marker {
            let r = (6.0 * (1.0 - age / 0.6) + 1.0) * u;
            let p = p + self.deck_shift(p);
            // (A ring on the ground.)
            draw_circle_lines(p.x, p.y, r, u, Color::new(1.0, 1.0, 0.5, 1.0 - age / 0.6));
        }
        if let Some(Mark::Tile(tx, ty)) = self.pointer_mark() {
            let c = if self.tile_solid(tx, ty) { Color::new(1.0, 0.3, 0.3, 0.4) } else { Color::new(1.0, 1.0, 1.0, 0.35) };
            let r = self.on_deck(Rect::new(tx as f32 * ts, ty as f32 * ts, ts, ts));
            draw_rectangle_lines(r.x, r.y, r.w, r.h, u, c);
        }
    }

    /// What is outlined in the world now, and how: the thing the pointer marks (a foe in red, a
    /// locked door or chest in the locked colour, anything else to use as usable), or in a fight on
    /// the hero's turn whoever the turn's cursor is on (a foe it can see, a companion) or the door it is on. The index is
    /// an entity's (`None`: the hero). While a lock menu is open, its thing, as locked.
    pub(super) fn outline_target(&self) -> Option<(Option<usize>, super::skin::Outline)> {
        use super::skin::Outline;
        if self.cutscene_active() || self.on_title() {
            return None;
        }
        if self.lock_menu_open() {
            return self.lock_menu_thing().map(|i| (Some(i), Outline::Locked));
        }
        if let Some(c) = self.fight.as_ref().filter(|_| self.players_turn() && !self.modal()) {
            let me = c.current();
            let Some(who) = self.who_at(c.cursor).filter(|w| *w != me.who) else {
                // (A door a click opens or shuts.)
                let door = self.fight_door_at(c.cursor).filter(|_| c.aim == super::turns::Aim::Move && self.who_at(c.cursor).is_none())?;
                return Some((Some(door), if self.shows_locked(door) { Outline::Locked } else { Outline::Usable }));
            };
            let foe = c.fighter(who).is_some_and(|f| f.side != me.side);
            if let Some(uid) = who.npc() {
                if foe && self.unseen_foe(uid) {
                    return None;
                }
            }
            return Some((self.who_index(who), if foe { Outline::Foe } else { Outline::Usable }));
        }
        let Some(Mark::Thing(i)) = self.pointer_mark() else { return None };
        let e = &self.loaded.entities[i];
        let kind = if e.kind == EntityKind::Character && e.hostile && e.max_hp > 0 && e.lying.corpse.is_none() {
            Outline::Foe
        } else if self.shows_locked(i) {
            Outline::Locked
        } else {
            Outline::Usable
        };
        Some((Some(i), kind))
    }

    /// `outline=`: what the outline round the thing in the world says (`usable`, `locked`, `foe`;
    /// `door`: a building's door under the pointer), `-` when nothing is outlined.
    pub(super) fn outline_status(&self) -> String {
        if let Some((_, k)) = self.outline_target() {
            return k.word().into();
        }
        if self.door_marked().is_some() {
            return "door".into();
        }
        "-".into()
    }

    /// A building's door under the pointer ([`Mark::Door`]): the door as the view shows it.
    fn door_marked(&self) -> Option<crate::building::SeenDoor> {
        if !matches!(self.pointer_mark(), Some(Mark::Door(..))) {
            return None;
        }
        self.building_under(self.mouse_world()).and_then(|(_, hit)| hit.door)
    }

    /// The outline round a building's door under the pointer (screen space, after the scene's
    /// outline): its opening in the wall as the view shows it, in the usable colour.
    pub(super) fn draw_door_outline(&self) {
        let Some(door) = self.door_marked() else { return };
        let v = self.view();
        // (A point `z` above the ground shows where the ground point `z * LIFT` back along the line
        // of sight would: `building::LIFT`.)
        let along = vec2(door.out.y, door.out.x) * (door.width / 2.0);
        let up = Vec2::splat(door.height) * crate::building::LIFT;
        let corners = [door.at - along, door.at + along, door.at + along - up, door.at - along - up].map(|p| v.to_screen(p));
        let c = super::skin::outline(super::skin::Outline::Usable);
        let w = 3.0 * (screen_height() / 720.0).clamp(1.0, 3.0);
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            draw_line(p.x, p.y, q.x, q.y, w, c);
            draw_circle(p.x, p.y, w / 2.0, c);
        }
    }

    /// What the pointer marks now: a thing a click does something with (framed: [`Game::reacts`],
    /// so scenery and furniture without a use are never framed), else the tile under it; nothing
    /// while the mouse rests (three seconds), a window is open or a cut-scene plays (its camera
    /// travels under a pointer that rests, and clicks wait for it anyway), nothing in the world
    /// while it is over the HUD ([`Mark::Hud`]); nothing while the clicks go elsewhere
    /// ([`MouseState::world`]: the pause menu, the map screen), and so nothing in a fight, whose
    /// clicks the turns take: their cursor and its target's panel are the fight's marks
    /// (`turns/ui.rs`), and a chest or a door can't be used by a click there.
    fn pointer_mark(&self) -> Option<Mark> {
        if self.mouse.idle > 3.0 || !self.mouse.world || self.modal() || self.lock_menu_open() || self.cutscene_active() || self.fight.is_some() {
            return None;
        }
        if self.hud_has_pointer() {
            return Some(Mark::Hud);
        }
        let (w, ts) = (self.mouse_world(), self.ts());
        match self.pick(w) {
            Some(Pick::Thing(i, _)) => return Some(Mark::Thing(i)),
            Some(Pick::Door(t)) => return Some(Mark::Door(t.0, t.1)),
            None => {}
        }
        let floor = self.floor_seen(w);
        let t = ((floor.x / ts).floor() as i32, (floor.y / ts).floor() as i32);
        self.loaded.map.in_bounds(t.0, t.1).then_some(Mark::Tile(t.0, t.1))
    }

    /// `marked=`: what the pointer marks, `NAME#UID@X,Y` (a thing: its name, else its
    /// definition; its tile), `door@X,Y` (a building's door: its doorway), `tile@X,Y`, `hud` (the
    /// pointer is over a part of the HUD: nothing in the world), or `-` (nothing: the mouse rests,
    /// a window is open, a cut-scene plays, a fight runs).
    pub(super) fn marked_status(&self) -> String {
        let ts = self.ts();
        match self.pointer_mark() {
            Some(Mark::Thing(i)) => {
                let e = &self.loaded.entities[i];
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                format!("{who}#{}@{},{}", e.uid, (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor())
            }
            Some(Mark::Tile(x, y)) => format!("tile@{x},{y}"),
            Some(Mark::Door(x, y)) => format!("door@{x},{y}"),
            Some(Mark::Hud) => "hud".into(),
            None => "-".into(),
        }
    }
}

/// What the pointer marks ([`Game::pointer_mark`]).
enum Mark {
    /// Entity K: something a click does something with.
    Thing(usize),
    /// A building's door drawn under the pointer: its doorway's tile.
    Door(i32, i32),
    Tile(i32, i32),
    /// The pointer is over a part of the HUD: nothing in the world is marked.
    Hud,
}

/// What a click is for ([`Game::pick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pick {
    /// Entity K, and the tile to talk from when it is someone across a counter's tile.
    Thing(usize, Option<TilePos>),
    /// A building's door: the tile of its doorway ([`Game::doorway`]).
    Door(TilePos),
}

/// What [`Game::plan_leap`] found.
pub(super) enum LeapPlan {
    None,
    /// A gap the hero clears: the path to its edge, the leap, the gap in feet, the steps of the
    /// whole way (the walk to the edge, the gap, the walk on from the landing).
    Leap(Vec<TilePos>, super::chasms::Leap, u32, usize),
    /// Only gaps wider than the hero's long jump.
    TooFar,
}

/// Whether a placed prop has something of its own that a click or E uses: an event (its
/// definition's or the placement's) waiting for it to be used (*Interact*, *Use item*), things
/// in it, a lock, a door, a seat or a bed, something to gather, a farm plot. (Events that wait
/// for a search, a fight or the clock don't count: clicking does nothing with those.)
pub(super) fn prop_has_use(def: Option<&crate::defs::PropDef>, placed: Option<&crate::entity::EntityInstance>) -> bool {
    let used = |t: &crate::events::Trigger| matches!(t.on, crate::events::TriggerOn::Interact | crate::events::TriggerOn::UseItem { .. });
    placed.is_some_and(|m| m.triggers.iter().any(used) || m.container.is_some() || m.lock.is_some())
        || def.is_some_and(|d| d.triggers.iter().any(used) || d.container.is_some() || d.lock.is_some() || d.door || d.use_spot.is_some() || d.gather.is_some() || d.plot)
}

/// Whether a prop was made a thing to use by hand, or is one to climb: its definition is
/// *Interactive* or climbable, or the placement has a name (events, scripts and quest steps
/// reach it by that).
pub(super) fn prop_made_usable(def: Option<&crate::defs::PropDef>, name: &str) -> bool {
    !name.is_empty() || def.is_some_and(|d| d.interactive || d.climb)
}

/// The floor just in front of the wall on footprint `r` where the line of sight through ground
/// point `p` meets its foot: the view looks from the south-east, so the point on the screen above
/// `p` lies on `p`'s line towards the viewer (world `(1, 1)`), and the wall's south or east face
/// stands where that line leaves its footprint.
pub(super) fn foot_in_front(r: Rect, p: Vec2) -> Vec2 {
    let t = (r.bottom() - p.y).min(r.right() - p.x).max(0.0);
    p + Vec2::splat(t + 1.0)
}

/// Whether screen point `s` is not below the near edges of a footprint whose corners show at
/// `corners` on the screen (in order round it): the two edges meeting at its lowest corner, taken
/// as whole lines. What stands upright on the footprint, however high, lies above them; the
/// ground in front of it, beside its lowest corner, below one of them.
pub(super) fn upright_holds(corners: &[Vec2; 4], s: Vec2) -> bool {
    let low = (0..4).max_by(|&a, &b| corners[a].y.total_cmp(&corners[b].y)).unwrap_or(0);
    let b = corners[low];
    let middle = corners.iter().copied().sum::<Vec2>() / 4.0;
    [corners[(low + 1) % 4], corners[(low + 3) % 4]].into_iter().all(|n| {
        let edge = n - b;
        // (A footprint without depth on the screen has no edge to cut by.)
        if edge.length_squared() < 1e-6 {
            return true;
        }
        let side = |q: Vec2| edge.perp_dot(q - b);
        let inside = side(middle);
        inside.abs() < 1e-6 || side(s) * inside.signum() >= -0.5 * edge.length()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn a_box_is_held_where_its_hull_is() {
        // A thin slab seen slanting: its corners low left to high right (a door's leaf on the screen).
        let slab = [vec2(0.0, 100.0), vec2(40.0, 80.0), vec2(4.0, 102.0), vec2(44.0, 82.0), vec2(0.0, 20.0), vec2(40.0, 0.0), vec2(4.0, 22.0), vec2(44.0, 2.0)];
        for s in [vec2(20.0, 50.0), vec2(2.0, 60.0), vec2(42.0, 40.0)] {
            assert!(crate::render::in_hull(&slab, s), "{s:?}");
        }
        // The corners of the rectangle round it are not on it (the floor beside and behind a door).
        for s in [vec2(2.0, 5.0), vec2(42.0, 98.0), vec2(60.0, 50.0), vec2(20.0, 99.0)] {
            assert!(!crate::render::in_hull(&slab, s), "{s:?}");
        }
        // Too few corners: nothing.
        assert!(!crate::render::in_hull(&[vec2(0.0, 0.0), vec2(1.0, 1.0)], vec2(0.5, 0.5)));
        // A triangle: inside, either way round; outside.
        let t = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(0.0, 10.0)];
        assert!(crate::render::in_triangle(t, vec2(2.0, 2.0)) && crate::render::in_triangle([t[2], t[1], t[0]], vec2(2.0, 2.0)));
        assert!(!crate::render::in_triangle(t, vec2(6.0, 6.0)));
    }

    #[test]
    fn a_wall_face_is_the_floor_at_its_foot() {
        // A thin wall along the foot of row 5 (y 184 to 192): a ground point behind it on the line
        // of sight lands just south of it, the same column of the screen; one in front stays.
        let wall = Rect::new(96.0, 184.0, 192.0, 8.0);
        let foot = foot_in_front(wall, vec2(180.0, 170.0));
        assert_eq!((foot.x - foot.y, (foot.y / 32.0).floor()), (10.0, 6.0), "{foot:?}");
        assert_eq!(foot_in_front(wall, vec2(200.0, 200.0)), vec2(201.0, 201.0));
        // An east-west wall's east end: the line leaves through its east face.
        let post = Rect::new(280.0, 160.0, 8.0, 32.0);
        assert_eq!(foot_in_front(post, vec2(270.0, 170.0)), vec2(289.0, 189.0));
    }

    #[test]
    fn the_floor_beside_a_tall_thing_is_floor() {
        // A footprint a tile square seen as a diamond 64 x 32 px: corners top, right, bottom, left.
        let corners = [vec2(100.0, 100.0), vec2(132.0, 116.0), vec2(100.0, 132.0), vec2(68.0, 116.0)];
        // Upright over it, however high: held.
        for s in [vec2(100.0, 120.0), vec2(100.0, 20.0), vec2(70.0, 110.0), vec2(130.0, 60.0), vec2(100.0, 131.0)] {
            assert!(upright_holds(&corners, s), "{s:?}");
        }
        // The ground beside its lowest corner, low in the rectangle round its picture: not held.
        for s in [vec2(72.0, 130.0), vec2(128.0, 130.0), vec2(140.0, 125.0), vec2(60.0, 122.0)] {
            assert!(!upright_holds(&corners, s), "{s:?}");
        }
        // Corners in either order round it, the same.
        let back = [corners[3], corners[2], corners[1], corners[0]];
        assert!(upright_holds(&back, vec2(100.0, 20.0)) && !upright_holds(&back, vec2(128.0, 130.0)));
    }

    /// The rule over the example's props as placed on its maps (what each has of its own; the
    /// runtime adds noticed traps and counters someone keeps): chests, doors, beds are marked,
    /// tables, kegs and crates placed without a use are not.
    #[test]
    fn only_the_example_props_that_do_something_are_marked() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = Project::load(&root).expect("the example loads");
        let (mut marked, mut not) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        for name in project.list_maps() {
            let map = project.load_map(&name).expect("its maps load");
            for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
                let def = project.db.prop(&e.def);
                if prop_has_use(def, Some(e)) || prop_made_usable(def, &e.name) {
                    marked.insert(e.def.clone());
                } else {
                    not.insert(e.def.clone());
                }
            }
        }
        for used in ["chest", "bed", "front_door"] {
            assert!(marked.contains(used), "{used} is marked; marked: {marked:?}");
        }
        for scenery in ["tavern_table", "small_table", "keg", "crate"] {
            assert!(not.contains(scenery), "{scenery} (placed without a use) isn't marked; not marked: {not:?}");
        }
        // A definition: the same rule without a placement.
        let table = project.db.prop("small_table");
        assert!(!prop_has_use(table, None) && !prop_made_usable(table, ""));
        assert!(prop_made_usable(table, "altar"), "a name given where it is placed makes it a thing to use");
        let sign = crate::defs::PropDef { interactive: true, ..Default::default() };
        assert!(prop_made_usable(Some(&sign), ""));
    }
}
