//! Collision: what stops a step (tiles, painted ground, decorations, entities: [`Game::rect_blocked_by`]) for whoever moves
//! ([`Mover`]), the occupancy rebuilt each frame, the free spot to arrive on, and a character stepping aside.

use super::*;

/// Seconds the player walks into a friendly character before it steps aside ([`Game::push_past`]).
const STEP_ASIDE_AFTER: f32 = 0.4;

/// The longest step (pixels) taken in one piece ([`Game::try_move`]): shorter than anything that stops a step is wide.
const LONGEST_STEP: f32 = 12.0;

/// Who moves, and whether the player walks it: that one (the hero, a member leading the walk or walked alone, `walking.rs`)
/// climbs ladders, walks over a drop's edge (and jumps or falls) and flies over chasms; who walks by itself keeps off them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Mover {
    who: Who,
    walked: bool,
}

impl Mover {
    pub(super) const HERO: Mover = Mover { who: Who::HERO, walked: true };

    /// `who` walked by the player.
    pub(super) fn walked(who: Who) -> Mover {
        Mover { who, walked: true }
    }

    /// `who` walking by itself.
    pub(super) fn itself(who: Who) -> Mover {
        Mover { who, walked: false }
    }
}

impl Game {
    pub(super) fn tile_solid(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        let k = (ty as u32 * m.width + tx as u32) as usize;
        // (A deck over a chasm is walked: its tiles stop no one, unless something raised a wall there.)
        self.loaded.solid.get(k).copied().unwrap_or(false) && !(self.loaded.bridged.contains(&(tx, ty)) && !self.loaded.walls.get(k).copied().unwrap_or(false))
    }

    /// Whether a solid decoration's hitbox overlaps `r` (world pixels).
    pub(super) fn decor_blocks(&self, r: Rect) -> bool {
        let m = &self.loaded.map;
        self.loaded.decor_index.near(r.x, r.y, r.w, r.h, crate::project::TILE_SIZE as f32 * 2.0).any(|i| {
            let d = &m.decor[i as usize];
            self.loaded.decor_looks.get(d.def as usize).is_some_and(|l| {
                let (x, y, w, h) = l.rect_at(d);
                // (Only where the collision layer doesn't say walkable; a round building only
                // where its round wall is.)
                l.solid && Rect::new(x, y, w, h).intersect(r).is_some_and(|o| !self.all_walkable(o)) && (!(l.round || l.room.is_some() || l.turned_at(d).is_some()) || l.overlaps_at(d, r))
            })
        })
    }

    /// Whether every tile under `r` is painted walkable in the collision layer.
    fn all_walkable(&self, r: Rect) -> bool {
        let m = &self.loaded.map;
        crate::grid::tiles_of_rect(r, self.ts()).into_iter().all(|(tx, ty)| m.in_bounds(tx, ty) && m.collision_at(tx as u32, ty as u32) == crate::map::CollisionOverride::Walkable)
    }

    /// For `status()`: the material under the player's feet ("-" = none) and how many the map
    /// paints with, e.g. `grass/3`.
    pub(super) fn ground_status(&self) -> String {
        let m = &self.loaded.map;
        let c = crate::ground::CELL as f32;
        // (The feet point is the hitbox's bottom edge: the cell just above it.)
        let v = m.ground.get((self.player().pos.x / c).floor() as i32, ((self.player().pos.y - 1.0) / c).floor() as i32);
        format!("{}/{}", m.material_of(v).unwrap_or("-"), m.materials.len())
    }

    /// Whether `r` (world pixels) is blocked inside tile (tx, ty): by the tile grid's walls and
    /// collision overrides, else by painted ground cells under `r` (exact shores and rocks; the
    /// tile grid itself counts a tile blocked only when half its cells are).
    fn tile_solid_cells(&self, tx: i32, ty: i32, r: Rect) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        match m.collision_at(tx as u32, ty as u32) {
            crate::map::CollisionOverride::Solid => return true,
            crate::map::CollisionOverride::Walkable => return false,
            crate::map::CollisionOverride::Auto => {}
        }
        if self.loaded.walls.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) {
            return true;
        }
        let ts = self.ts();
        r.intersect(Rect::new(tx as f32 * ts, ty as f32 * ts, ts, ts)).is_some_and(|p| {
            if self.loaded.bridged.contains(&(tx, ty)) {
                // (A deck over a chasm: its chasm cells under the deck are walked over.)
                let decks = &self.loaded.decks;
                return self.loaded.materials.rect_blocked_where(&m.ground, p.x, p.y, p.w, p.h, |v, at| !(self.loaded.materials.chasm_of(v).is_some() && decks.covers(at)));
            }
            self.loaded.materials.rect_blocked(&m.ground, p.x, p.y, p.w, p.h)
        })
    }

    /// [`Self::tile_solid_cells`] for the hero flying: chasm cells and chasm tiles don't block.
    fn tile_solid_flying(&self, tx: i32, ty: i32, r: Rect) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        match m.collision_at(tx as u32, ty as u32) {
            crate::map::CollisionOverride::Solid => return true,
            crate::map::CollisionOverride::Walkable => return false,
            crate::map::CollisionOverride::Auto => {}
        }
        if self.loaded.walls.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) {
            return true;
        }
        let ts = self.ts();
        r.intersect(Rect::new(tx as f32 * ts, ty as f32 * ts, ts, ts)).is_some_and(|p| self.loaded.materials.rect_blocked_flying(&m.ground, p.x, p.y, p.w, p.h))
    }

    /// Whether shots and sight stop at (tx, ty): a solid tile that isn't low, a solid prop that
    /// isn't low, or the map's edge. Low obstacles (fences, water, barrels) stop only walking.
    pub(super) fn blocks_shot(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        self.loaded.shot.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_HIGH)
    }

    /// A ladder tile at (tx, ty).
    fn tile_ladder(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        m.in_bounds(tx, ty) && self.loaded.ladder.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false)
    }

    /// Tiles characters don't walk onto: solid ones, ladders (only the player climbs) and drops.
    pub(super) fn tile_blocks_npc(&self, tx: i32, ty: i32) -> bool {
        self.tile_solid(tx, ty) || self.tile_ladder(tx, ty) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_DROP)
    }

    /// The one walked (the hero, a member walked alone) stands on a ladder (feet on a ladder tile).
    pub(super) fn climbing(&self) -> bool {
        let t = self.walked_tile();
        let seated = match self.walked() {
            Some(i) => self.loaded.entities[i].routine.npc_seat.is_some(),
            None => self.furniture.seat.is_some(),
        };
        !seated && self.tile_ladder(t.0, t.1)
    }

    /// Marks the tiles every active solid entity stands on (once per frame, and when a map is
    /// entered): planning and collision read [`Loaded::occupancy`] instead of scanning entities.
    pub(super) fn rebuild_occupancy(&mut self) {
        let ts = self.ts();
        let db = &self.project.db;
        let Loaded { entities, occupancy, .. } = &mut self.loaded;
        occupancy.clear();
        for e in entities.iter().filter(|e| e.active && e.solid) {
            if let Some(t) = e.body.turned_at(e.body.pos) {
                occupancy.add_turned(&t, e.low, ts);
                continue;
            }
            occupancy.add(e.kind, e.body.rect(), ts);
            if e.kind == EntityKind::Prop && !e.low {
                occupancy.add_high(e.body.rect(), ts);
            }
        }
        // Who stands near each block of tiles, for collision's narrow phase: everyone, since a
        // door may close (turn solid) before the next rebuild.
        for (i, e) in entities.iter().enumerate() {
            occupancy.list(i, e.uid, e.body.rect(), ts);
        }
        occupancy.listed_all(entities.len(), entities.last().map_or(0, |e| e.uid));
        // Placed props that are difficult terrain or obscure (a bush to gather): their tile.
        for e in entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(d) = db.prop(&e.def).filter(|d| d.difficult || d.obscures) else { continue };
            let (x, y) = crate::grid::feet_tile(e.body.pos, ts);
            occupancy.mark(x, y, if d.difficult { occupancy::OCC_ROUGH } else { 0 } | if d.obscures { occupancy::OCC_FOLIAGE } else { 0 });
        }
        self.refresh_decks();
    }

    /// Marks entity `i` after it appeared or was moved by more than a tile within a frame
    /// (spawned, dropped, teleported, placed, got up), so collision sees it before the next
    /// rebuild. Steps through `try_move` don't need it.
    pub(super) fn occupy(&mut self, i: usize) {
        let ts = self.ts();
        let Loaded { entities, occupancy, .. } = &mut self.loaded;
        if let Some(e) = entities.get(i) {
            occupancy.list(i, e.uid, e.body.rect(), ts);
        }
        if let Some(e) = entities.get(i).filter(|e| e.active && e.solid) {
            if let Some(t) = e.body.turned_at(e.body.pos) {
                occupancy.add_turned(&t, e.low, ts);
                return;
            }
            occupancy.add(e.kind, e.body.rect(), ts);
            if e.kind == EntityKind::Prop && !e.low {
                occupancy.add_high(e.body.rect(), ts);
            }
        }
    }

    /// A solid prop stands on the tile (routes go round it).
    pub(super) fn prop_blocks(&self, x: i32, y: i32) -> bool {
        self.loaded.occupancy.has(x, y, occupancy::OCC_PROP)
    }

    pub(super) fn rect_blocked(&self, r: Rect, mover: Mover, check_player: bool) -> bool {
        self.rect_blocked_by(r, mover, check_player, None)
    }

    /// `rect_blocked`, except by entities overlapping `from` (where the mover stands now).
    fn rect_blocked_by(&self, r: Rect, mover: Mover, check_player: bool, from: Option<Rect>) -> bool {
        let ts = self.ts();
        let x0 = (r.x / ts).floor() as i32;
        let y0 = (r.y / ts).floor() as i32;
        let x1 = ((r.x + r.w - 0.001) / ts).floor() as i32;
        let y1 = ((r.y + r.h - 0.001) / ts).floor() as i32;
        // (The one the player walks crosses chasms flying: `chasms.rs`.)
        let over = !self.loaded.chasms.is_empty() && mover.walked && self.who_flies(mover.who);
        // Characters keep off ladders and drops; the player climbs and falls.
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let cells = if over { self.tile_solid_flying(tx, ty, r) } else { self.tile_solid_cells(tx, ty, r) };
                if cells || (!mover.walked && (self.tile_ladder(tx, ty) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_DROP))) {
                    return true;
                }
            }
        }
        if check_player && self.player().rect().overlaps(&r) {
            return true;
        }
        if self.loaded.occupancy.any_in(r, ts, occupancy::OCC_DECOR) && self.decor_blocks(r) {
            return true;
        }
        // Broad phase: no solid entity near any tile of `r` means none can overlap it.
        if !self.loaded.occupancy.any_in(r, ts, occupancy::OCC_NEAR) {
            return false;
        }
        self.any_near(r, |e| e.active && e.solid && e.who() != mover.who && e.body.overlaps(&r) && !from.is_some_and(|f| e.kind == EntityKind::Character && e.body.rect().overlaps(&f)))
    }

    /// Whether an entity that may overlap `r` (one listed near it by the occupancy, or added to
    /// the list since) is one `blocks` says yes to: collision's narrow phase without a look at
    /// every entity of the map. Every entity is asked when the list was cut since the occupancy
    /// listed it.
    fn any_near(&self, r: Rect, blocks: impl Fn(&RtEntity) -> bool) -> bool {
        let entities = &self.loaded.entities;
        let Some(listed) = self.loaded.occupancy.listed(|i| entities.get(i).map(|e| e.uid)) else {
            return entities.iter().any(blocks);
        };
        self.loaded.occupancy.near(r, self.ts()).any(|(i, _)| entities.get(i).is_some_and(&blocks)) || entities.get(listed..).is_some_and(|new| new.iter().any(&blocks))
    }

    /// For tests: the indexes the update keeps instead of searching every entity agree with the
    /// search. For every entity's hitbox (and the hitbox a tile further each way, where it may be
    /// by the next frame), the entities overlapping it that the occupancy finds are those a
    /// search of every entity finds; every entity's placed instance found by uid is the one a
    /// search of the map's placed entities finds. The error says the first that doesn't.
    #[doc(hidden)]
    pub fn indexes_agree(&self) -> Result<(), String> {
        let ts = self.ts();
        for e in &self.loaded.entities {
            let r = e.body.rect();
            for (dx, dy) in [(0.0, 0.0), (ts * 0.9, 0.0), (-ts * 0.9, 0.0), (0.0, ts * 0.9), (0.0, -ts * 0.9)] {
                let at = Rect::new(r.x + dx, r.y + dy, r.w, r.h);
                for other in &self.loaded.entities {
                    let it = |o: &RtEntity| o.uid == other.uid && o.body.rect().overlaps(&at);
                    if self.any_near(at, it) != self.loaded.entities.iter().any(it) {
                        return Err(format!("near {} ({} at {:.0},{:.0}): the occupancy and a search disagree about {} ({})", e.uid, e.def, at.x, at.y, other.uid, other.def));
                    }
                }
            }
            let (found, searched) = (self.loaded.placed(e.uid).map(|p| p as *const _), self.loaded.map.entities.iter().find(|p| p.uid == e.uid).map(|p| p as *const _));
            if found != searched {
                return Err(format!("the placed entity of {} ({}): the index and a search disagree", e.uid, e.def));
            }
        }
        Ok(())
    }

    /// Where `mover` (hitbox `body`) can stand near `pos`: `pos` itself if the hitbox is free
    /// there, else the nearest spot whole tiles away (searching rings around it) that is free.
    /// Characters are kept off ladders (a character put on one couldn't move again).
    pub(super) fn free_spot(&self, body: &Body, pos: Vec2, mover: Mover) -> Vec2 {
        let ts = self.ts();
        let fits = |p: Vec2| !self.rect_blocked(body.rect_at(p), mover, false);
        if fits(pos) {
            return pos;
        }
        for r in 1..=12i32 {
            let mut ring: Vec<Vec2> = (-r..=r)
                .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                .filter(|(dx, dy)| dx.abs().max(dy.abs()) == r)
                .map(|(dx, dy)| pos + vec2(dx as f32, dy as f32) * ts)
                .collect();
            ring.sort_by(|a, b| a.distance_squared(pos).total_cmp(&b.distance_squared(pos)));
            if let Some(p) = ring.into_iter().find(|p| fits(*p)) {
                // (Said for the hero alone: a party finds its places beside him, all the time.)
                if mover.who.is_hero() {
                    crate::say!(Game, "arrival at {:.0},{:.0} on {} is blocked; moved to {:.0},{:.0}", pos.x, pos.y, self.loaded.map.name, p.x, p.y);
                }
                return p;
            }
        }
        crate::say!(Game, "no free spot near {:.0},{:.0} on {}", pos.x, pos.y, self.loaded.map.name);
        pos
    }

    /// The player walks into a friendly character standing in the way (a guard in a gate, a
    /// villager in a doorway): after [`STEP_ASIDE_AFTER`] seconds it steps to a free tile beside
    /// it, or ahead out of a narrow passage, so no character can shut the player in.
    pub(super) fn push_past(&mut self, dir: Vec2, before: Vec2, want: f32, dt: f32) {
        // (The one walked: a member walked alone too, `walking.rs`.)
        let blocked = self.walked_body().pos.distance(before) < want * 0.5;
        let probe = self.walked_body().rect_at(before + dir * 3.0);
        let blocker = if blocked {
            self.loaded.entities.iter().position(|e| {
                e.active && e.solid && e.kind == EntityKind::Character && !e.hostile && !e.away && e.body.move_target.is_none() && e.routine.npc_seat.is_none() && e.body.rect().overlaps(&probe)
            })
        } else {
            None
        };
        let Some(i) = blocker else {
            self.party.bump = None;
            return;
        };
        let uid = self.loaded.entities[i].uid;
        let t = match self.party.bump {
            Some((u, t)) if u == uid => t + dt,
            _ => dt,
        };
        if t < STEP_ASIDE_AFTER {
            self.party.bump = Some((uid, t));
            return;
        }
        self.party.bump = None;
        if let Some(spot) = self.aside_spot(i, dir) {
            self.loaded.entities[i].body.move_target = Some(spot);
        }
    }

    /// A free tile for character `i` to step to out of the way of the player walking `dir`: to
    /// either side first, else straight ahead.
    fn aside_spot(&self, i: usize, dir: Vec2) -> Option<Vec2> {
        let e = &self.loaded.entities[i];
        let t = self.tile_of(e.body.pos);
        let fwd = if dir.x.abs() >= dir.y.abs() { (dir.x.signum() as i32, 0) } else { (0, dir.y.signum() as i32) };
        let side = (fwd.1, fwd.0);
        // The side nearer to where it stands within its tile first (less of a jump).
        let off = e.body.pos - self.tile_spot(t);
        let first = if off.x * side.0 as f32 + off.y * side.1 as f32 >= 0.0 { 1 } else { -1 };
        [(side.0 * first, side.1 * first), (-side.0 * first, -side.1 * first), fwd]
            .into_iter()
            .map(|(dx, dy)| self.tile_spot((t.0 + dx, t.1 + dy)))
            .find(|p| !self.rect_blocked(e.body.rect_at(*p), Mover::itself(e.who()), true))
    }

    /// Moves along each axis separately so actors slide along walls; a long step (a hastened runner on a slow machine) in pieces,
    /// so that it doesn't end behind a wall.
    pub(super) fn try_move(&self, body: &Body, delta: Vec2, mover: Mover, check_player: bool) -> Vec2 {
        let n = (delta.length() / LONGEST_STEP).ceil().clamp(1.0, 64.0);
        if n <= 1.0 {
            return self.try_step(body, delta, mover, check_player);
        }
        let mut b = body.clone();
        for _ in 0..n as u32 {
            b.pos = self.try_step(&b, delta / n, mover, check_player);
        }
        b.pos
    }

    /// One piece of [`Game::try_move`].
    fn try_step(&self, body: &Body, delta: Vec2, mover: Mover, check_player: bool) -> Vec2 {
        // Characters it already overlaps don't block it (several leaving one door at once
        // start on the same spot: they can walk apart).
        let now = body.rect();
        let blocked = |r: Rect| self.rect_blocked_by(r, mover, check_player, Some(now));
        let mut p = body.pos;
        let nx = p + vec2(delta.x, 0.0);
        if delta.x != 0.0 && !blocked(body.rect_at(nx)) {
            p = nx;
        }
        let ny = p + vec2(0.0, delta.y);
        if delta.y != 0.0 && !blocked(body.rect_at(ny)) {
            p = ny;
        }
        p
    }
}
