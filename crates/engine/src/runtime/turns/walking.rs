//! Steps on the grid in a fight: where a creature can go ([`Reach`], [`Game::reachable`]), its walk on the screen ([`Game::walk`]) and what is
//! set off on the way.

use super::*;

/// The feet of the end of the walk `run` (tiles one after the other) that go straight at a space of `sn` tiles at `at`: every
/// step nearer, none more than a tile off the line. `n`: the walker's own size in tiles.
fn straight_run(run: &[TilePos], n: i32, at: TilePos, sn: i32) -> u32 {
    let Some(end) = run.last().copied() else { return 0 };
    let far = |t: &TilePos| rules::space_dist(rules::space_anchor(*t, n), n, at, sn);
    for k in 0..run.len() - 1 {
        let (part, s) = (&run[k..], run[k]);
        let (dx, dy) = ((end.0 - s.0) as f32, (end.1 - s.1) as f32);
        let on_line = |p: &TilePos| (dx * (p.1 - s.1) as f32 - dy * (p.0 - s.0) as f32).abs() <= dx.hypot(dy) + 1e-3;
        if part.windows(2).all(|w| far(&w[1]) < far(&w[0])) && part.iter().all(on_line) {
            return dx.abs().max(dy.abs()) as u32 * rules::FEET_PER_TILE;
        }
    }
    0
}

/// Where a creature can walk this turn: the tiles it may end on (tile -> feet it costs, the tile
/// before it; the map the overlay, clicks and the AI read) and the allies' tiles it only passes.
/// (Until 0.31 a path through an ally's tile was lost: the walk didn't happen.) Kept in the tiles' order: of tiles as good
/// as one another the AI takes the first, so the same seed gives the same fight (a hash map's order differs every run).
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct Reach {
    pub tiles: std::collections::BTreeMap<TilePos, (u32, TilePos)>,
    pub passed: std::collections::BTreeMap<TilePos, (u32, TilePos)>,
}

impl std::ops::Deref for Reach {
    type Target = std::collections::BTreeMap<TilePos, (u32, TilePos)>;
    fn deref(&self) -> &Self::Target {
        &self.tiles
    }
}

impl Game {
    /// The fighters' tiles (the living ones), but `except`.
    pub(in crate::runtime) fn fighter_tiles(&self, except: Who) -> Vec<(Who, Side, TilePos)> {
        let Some(c) = &self.fight else { return Vec::new() };
        // (Every tile of a big creature's space; one out of the world, Banishment, stands in nobody's way.)
        c.order.iter().filter(|f| f.who != except && !f.out && !self.apart(f.who)).flat_map(|f| self.who_space(f.who).into_iter().map(move |t| (f.who, f.side, t))).collect()
    }

    // ---------------------------------------------------------------------------- moving

    /// Whether a creature can't step onto `t`: a walker [`Game::terrain_closed`], a flier only
    /// what stops shots too (walls, solid ground, props that aren't low).
    pub(in crate::runtime) fn closed_for(&self, t: TilePos, fly: bool) -> bool {
        if fly {
            // (A cage's bars hold fliers too: Forcecage.)
            self.blocks_shot(t.0, t.1) || self.cage_bars_at(t)
        } else {
            self.terrain_closed(t)
        }
    }

    /// Whether `who` flies (a fly speed in its stat block): it crosses water, pits and low
    /// obstacles in fights.
    pub(in crate::runtime) fn who_flies(&self, who: Who) -> bool {
        self.who_block(who).is_some_and(|b| b.speeds.fly > 0) || conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Fly { .. }))
    }

    /// A tile no one walks onto, whoever stands where: off the map, blocked ground, a solid prop.
    pub(in crate::runtime) fn terrain_closed(&self, t: TilePos) -> bool {
        // (A thin wall's tile with a room across too: fights go tile by tile, without the edges route
        // planning cuts, `Occupancy::thin`.)
        !self.loaded.map.in_bounds(t.0, t.1) || self.tile_blocks_npc(t.0, t.1) || self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_PROP) || self.loaded.occupancy.thin(t.0, t.1)
    }

    /// Walking distances (steps) to `goals` over the terrain (creatures don't block), out to
    /// `limit` steps: the AI's way round trees and walls to a foe.
    pub(in crate::runtime) fn walk_distances(&self, goals: &[TilePos], limit: i32, fly: bool) -> std::collections::HashMap<TilePos, i32> {
        distance_field(goals, limit, |t| self.closed_for(t, fly))
    }

    /// Where a creature can walk this turn: tile -> (feet it costs, the tile before it); the
    /// allies' tiles it passes on the way are kept apart (`Reach::passed`).
    pub(in crate::runtime) fn reachable(&self, who: Who) -> Reach {
        let mut out = std::collections::HashMap::new();
        let Some(c) = &self.fight else { return Reach::default() };
        let Some(me) = c.fighter(who) else { return Reach::default() };
        let left = c.turn.speed.saturating_sub(c.turn.moved);
        let start = self.who_tile(who);
        // (At the bottom of a chasm: nowhere but out, by climbing: `chasms.rs`.)
        if self.in_chasm(who) {
            out.insert(start, (0, start));
            return Reach { tiles: out.into_iter().collect(), passed: Default::default() };
        }
        let n = self.space_n(who);
        let my_size = self.who_size(who);
        let fighters = self.fighter_tiles(who);
        let fly = self.who_flies(who);
        // Frightened: no step closer to the source of its fear while it sees it.
        let fear = self.fear_in_sight(who).map(|s| {
            let (at, sn) = (self.space_anchor(s), self.space_n(s));
            (at, sn, rules::space_dist(rules::space_anchor(start, n), n, at, sn))
        });
        // Who stands on a tile: an ally's space can be passed (as difficult terrain), a foe's only
        // when one of the two is two sizes larger or more; nobody ends on another's space.
        // (Halfling Nimbleness: through any larger creature's space.)
        let nimble = self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::Nimble));
        let passable = |w: Who, s: Side| s == me.side || (my_size as i32 - self.who_size(w) as i32).abs() >= 2 || (nimble && self.who_size(w) > my_size);
        // Long jumps over pits and ledges' edges (walkers of one tile): STR feet after a run-up
        // of 10 ft straight at the gap this turn, half from standing; each foot jumped costs one.
        // (A chasm too: jumped as a gap, never walked into.)
        let jumper = (!fly && n == 1).then(|| (self.who_jump_score(who), self.who_jump_times(who), c.turn.moved));
        let is_drop = |t: TilePos| self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_DROP) || self.chasm_at(t).is_some();
        let kept_in = self.area_keeps_out(start, who);
        let rough_auras = self.aura_rough(who);
        out.insert(start, (0, start));
        let mut open = std::collections::BinaryHeap::new();
        open.push(std::cmp::Reverse((0u32, start)));
        while let Some(std::cmp::Reverse((cost, t))) = open.pop() {
            if out.get(&t).is_some_and(|(c, _)| *c < cost) {
                continue;
            }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let f = (t.0 + d.0, t.1 + d.1);
                let Some((space, squeezed)) = self.space_for(f, n, fly) else { continue };
                let mut through = false;
                if fighters.iter().any(|(w, s, p)| space.contains(p) && {
                    through = true;
                    !passable(*w, *s)
                }) {
                    continue;
                }
                if fear.is_some_and(|(at, sn, d0)| rules::space_dist(rules::space_anchor(f, n), n, at, sn) < d0) {
                    continue;
                }
                // (Antilife Shell: not into the area that keeps it out, unless it stood in it already.)
                if !kept_in && space.iter().any(|p| self.area_keeps_out(*p, who)) {
                    continue;
                }
                // A diagonal step, unless both corners are walls (no squeezing through).
                if n == 1 && d.0 != 0 && d.1 != 0 && !diagonal_ok(self.closed_for((t.0 + d.0, t.1), fly), self.closed_for((t.0, t.1 + d.1), fly)) {
                    continue;
                }
                // (Difficult ground under any of its tiles, an opening one size smaller, or another's
                // space: Difficult Terrain, double; SRD 5.2.1.)
                let rough = squeezed || through || space.iter().any(|p| self.difficult_at(*p) || self.area_difficult(*p, who) || rough_auras.contains(p));
                let nc = cost + rules::step_cost(rough);
                if nc > left {
                    continue;
                }
                if out.get(&f).is_none_or(|(c, _)| nc < *c) {
                    out.insert(f, (nc, t));
                    open.push(std::cmp::Reverse((nc, f)));
                }
            }
            let Some((strength, times, moved)) = jumper else { continue };
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let first = (t.0 + d.0, t.1 + d.1);
                if !is_drop(first) || (self.tile_solid(first.0, first.1) && self.chasm_at(first).is_none()) {
                    continue;
                }
                let (gap, land) = crate::runtime::movement::gap_along(first, d, 8, is_drop);
                if self.space_for(land, 1, false).is_none() || fighters.iter().any(|(_, _, p)| *p == land) {
                    continue;
                }
                // The run-up: the two tiles before the gap can be walked straight at it for the
                // same cost (this turn's moves before the path count too).
                let back = |k: i32| (t.0 - d.0 * k, t.1 - d.1 * k);
                let at = |p: TilePos| out.get(&p).map(|(c, _)| *c);
                let step = rules::FEET_PER_TILE;
                let run_up = if t == start {
                    moved >= 2 * step
                } else if at(back(1)) == Some(cost.saturating_sub(step)) && cost >= step {
                    back(1) == start && moved >= step || back(1) != start && at(back(2)) == Some(cost.saturating_sub(2 * step)) && cost >= 2 * step
                } else {
                    false
                };
                let reach_ft = (crate::runtime::movement::long_jump_ft(strength, run_up) as f32 * times) as u32;
                if gap as u32 * rules::FEET_PER_TILE > reach_ft {
                    continue;
                }
                let nc = cost + (gap as u32 + 1) * rules::FEET_PER_TILE;
                if nc <= left && out.get(&land).is_none_or(|(c, _)| nc < *c) {
                    out.insert(land, (nc, t));
                    open.push(std::cmp::Reverse((nc, land)));
                }
            }
        }
        // Spaces with someone on them can be passed, not ended on (kept for the paths through them).
        let (tiles, passed) = out.into_iter().partition(|(f, _)| *f == start || self.space_for(*f, n, fly).is_none_or(|(space, _)| !fighters.iter().any(|(_, _, p)| space.contains(p))));
        Reach { tiles, passed }
    }

    /// The tiles an `n`-tile creature takes with its feet on `feet`, if the terrain lets it stand
    /// there: its whole square, or (squeezing, `true`) the square one size smaller.
    pub(in crate::runtime) fn space_at(&self, feet: TilePos, n: i32) -> Option<(Vec<TilePos>, bool)> {
        self.space_for(feet, n, false)
    }

    /// [`Game::space_at`] for a flier too (`fly`: over water, pits and low obstacles).
    pub(in crate::runtime) fn space_for(&self, feet: TilePos, n: i32, fly: bool) -> Option<(Vec<TilePos>, bool)> {
        let open = |t: &TilePos| !self.closed_for(*t, fly);
        let full = rules::footprint(rules::space_anchor(feet, n), n);
        if full.iter().all(open) {
            return Some((full, false));
        }
        if n > 1 {
            let small = rules::footprint(rules::space_anchor(feet, n - 1), n - 1);
            if small.iter().all(open) {
                return Some((small, true));
            }
        }
        None
    }

    /// Whether `who` stands squeezed into a space smaller than it (a Large creature in a
    /// corridor): only its moves cost more there (SRD 5.2.1, *Difficult Terrain*: a narrow opening
    /// sized for a creature one size smaller); `status` marks it.
    pub(in crate::runtime) fn squeezed(&self, who: Who) -> bool {
        let n = self.space_n(who);
        n > 1 && self.space_at(self.who_tile(who), n).is_some_and(|s| s.1)
    }

    /// A path from the reach map (excludes the start), also through allies' tiles.
    pub(in crate::runtime) fn path_to(reach: &Reach, start: TilePos, goal: TilePos) -> Vec<TilePos> {
        let mut path = Vec::new();
        let mut t = goal;
        while t != start {
            // (A reach map of another start tile leads nowhere: no path.)
            if path.len() > reach.tiles.len() + reach.passed.len() {
                return Vec::new();
            }
            path.push(t);
            match reach.tiles.get(&t).or_else(|| reach.passed.get(&t)) {
                Some((_, prev)) => t = *prev,
                None => return Vec::new(),
            }
        }
        path.reverse();
        path
    }

    /// Difficult terrain: the painted ground's material says so, or a rough decoration
    /// (undergrowth, rubble) stands there.
    pub(in crate::runtime) fn difficult_at(&self, t: TilePos) -> bool {
        if self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_ROUGH) {
            return true;
        }
        let m = &self.loaded.map;
        let per = (crate::project::TILE_SIZE / crate::ground::CELL) as i32;
        let v = m.ground.get(t.0 * per + per / 2, t.1 * per + per / 2);
        m.material_of(v).and_then(|id| self.project.db.material(id)).is_some_and(|d| d.difficult)
    }

    /// How far (feet) the fighter whose turn it is has just run straight at `target`, since its last attack roll and up to
    /// where it stands now (SRD 5.2.1: "moved 20+ feet straight toward it immediately before the hit"); 0 for anyone else.
    pub(in crate::runtime) fn run_ft(&self, who: Who, target: Who) -> u32 {
        let Some(c) = self.fight.as_ref().filter(|c| c.current().who == who) else { return 0 };
        if c.turn.run.last() != Some(&self.who_tile(who)) {
            return 0;
        }
        straight_run(&c.turn.run, self.space_n(who), self.space_anchor(target), self.space_n(target))
    }

    /// The straight line of steps from where `who` stands to `goal`, when nothing on it slows or stops it; None = no such way.
    fn straight_way(&self, who: Who, reach: &Reach, goal: TilePos) -> Option<Vec<TilePos>> {
        let (here, fly, one) = (self.who_tile(who), self.who_flies(who), self.space_n(who) == 1);
        let (dx, dy) = (goal.0 - here.0, goal.1 - here.1);
        let steps = dx.abs().max(dy.abs());
        let mut way = Vec::new();
        let mut last = here;
        for k in 1..=steps {
            let at = |d: i32| (d as f32 * k as f32 / steps as f32).round() as i32;
            let t = (here.0 + at(dx), here.1 + at(dy));
            let cost = reach.tiles.get(&t).or_else(|| reach.passed.get(&t))?.0;
            let corner = one && t.0 != last.0 && t.1 != last.1 && !diagonal_ok(self.closed_for((t.0, last.1), fly), self.closed_for((last.0, t.1), fly));
            if cost != k as u32 * rules::FEET_PER_TILE || corner {
                return None;
            }
            way.push(t);
            last = t;
        }
        (!way.is_empty() && reach.tiles.contains_key(&goal)).then_some(way)
    }

    /// Whether what a charge adds to `spec` counts against `target` now: the run is long enough and the target not too big.
    pub(super) fn charges(&self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        let ft = spec.charge_ft();
        ft > 0 && self.run_ft(who, target) >= ft && self.charge_fits(target, spec)
    }

    fn charge_fits(&self, target: Who, spec: &AttackSpec) -> bool {
        let size = self.who_size(target);
        spec.riders.iter().filter(|r| r.moved_ft > 0).map(|r| r.max_size).chain(spec.extra.iter().filter(|x| x.moved_ft > 0).map(|x| x.max_size)).any(|z| z.is_none_or(|z| size <= z))
    }

    /// The shortest straight run of the AI's `who` this turn that ends with one of `foes` (standing) in reach of an attack
    /// that asks for a charge, long enough for it; None = none.
    pub(super) fn charge_way(&self, who: Who, specs: &[AttackSpec], foes: &[Who], reach: &Reach) -> Option<Vec<TilePos>> {
        let (here, n) = (self.who_tile(who), self.space_n(who));
        let mut best: Option<Vec<TilePos>> = None;
        for spec in specs.iter().filter(|s| s.charge_ft() > 0 && !s.ranged) {
            for foe in foes.iter().copied().filter(|f| self.charge_fits(*f, spec) && !self.fight.as_ref().and_then(|c| c.fighter(*f)).is_some_and(|x| x.down)) {
                let (at, sn) = (self.space_anchor(foe), self.space_n(foe));
                for goal in reach.keys().filter(|t| rules::space_dist(rules::space_anchor(**t, n), n, at, sn) <= spec.reach.max(1)) {
                    let Some(way) = self.straight_way(who, reach, *goal).filter(|w| best.as_ref().is_none_or(|b| w.len() < b.len())) else { continue };
                    let run: Vec<TilePos> = std::iter::once(here).chain(way.iter().copied()).collect();
                    if straight_run(&run, n, at, sn) >= spec.charge_ft() {
                        best = Some(way);
                    }
                }
            }
        }
        best
    }

    /// Starts walking the current fighter along `path` (paid as it goes). A fighter the player plays
    /// whose way jumps over a chasm is asked first (`chasms.rs`: the walk waits for *Jump across*).
    pub(in crate::runtime) fn walk(&mut self, path: Vec<TilePos>) {
        if self.offer_fight_jump(&path) {
            return;
        }
        // (One whose attack asks for a charge runs straight where it can: as short a way as any.)
        let who = self.fight.as_ref().map(|c| c.current().who);
        let path = match (who, path.last()) {
            (Some(who), Some(goal)) if path.len() > 2 && self.attack_specs(who).iter().any(|s| s.charge_ft() > 0) => self.straight_way(who, &self.reachable(who), *goal).unwrap_or(path),
            _ => path,
        };
        if let Some(c) = &mut self.fight {
            c.walking = path;
        }
    }

    /// The walk on screen, a tile at a time (the body's move target walks it there): each step
    /// costs its feet and may draw opportunity attacks. Returns true while walking.
    pub(super) fn update_walk(&mut self, _dt: f32) -> bool {
        let Some(c) = &self.fight else { return false };
        let who = c.current().who;
        let side = c.current().side;
        let fast = c.fast;
        // Still on the way to the last tile.
        let stepping = match self.who_index(who) {
            None => self.player().move_target.is_some(),
            Some(i) => self.loaded.entities[i].body.move_target.is_some(),
        };
        if stepping {
            return true;
        }
        let Some(c) = &mut self.fight else { return false };
        if c.walking.is_empty() {
            return false;
        }
        let next = c.walking.remove(0);
        let from = self.who_tile(who);
        // (A long jump over a gap: a foot of movement per foot jumped.)
        let span = (next.0 - from.0).abs().max((next.1 - from.1).abs());
        let cost = if span > 1 { span as u32 * rules::FEET_PER_TILE } else { rules::step_cost(self.difficult_at(next) || self.area_difficult(next, who) || self.aura_rough(who).contains(&next)) };
        if span > 1 {
            let name = self.who_name(who);
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("jumps across")));
        }
        let disengaged = self.fight.as_ref().is_some_and(|c| c.turn.disengaged);
        // Leaving a foe's reach without Disengage: its opportunity attack (a reaction).
        if !disengaged {
            // (Not the creature it drags along: it comes with it.)
            let dragged = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling);
            let foes: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && !f.out && !f.down && self.may_react(f) && Some(f.who) != dragged).map(|f| f.who).collect());
            for foe in foes {
                // (One the first blow stopped goes no further: nobody else strikes at a leaving.)
                if !self.walks_on(who) {
                    break;
                }
                let (fa, fnn) = (self.space_anchor(foe), self.space_n(foe));
                // (Its melee reach: a glaive's two tiles; from its whole space to the mover's.)
                let r = self.melee_spec(foe).map_or(1, |s| s.reach.max(1));
                let mn = self.space_n(who);
                let near = |t: TilePos| rules::space_dist(rules::space_anchor(t, mn), mn, fa, fnn) <= r;
                if near(from) && !near(next) && self.can_strike_leaving(foe) && !self.chasm_apart(foe, who) {
                    if let Some(spec) = self.melee_spec(foe) {
                        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(foe)) {
                            f.reacted = true;
                        }
                        let name = self.who_name(foe);
                        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("opportunity attack")));
                        self.resolving.opportunity = true;
                        self.make_attack(foe, who, &spec);
                        self.resolving.opportunity = false;
                    }
                }
            }
        }
        // (A hit may have put it down.)
        if !self.walks_on(who) {
            if let Some(c) = &mut self.fight {
                c.walking.clear();
                c.then_attack = None;
                c.then_pick_up = None;
            }
            return true;
        }
        let ts = self.ts();
        // (A big creature's feet: the bottom middle of its square.)
        let n = self.space_n(who);
        let to = if n > 1 { self.space_feet(rules::space_anchor(next, n), n) } else { feet_spot(next, ts) };
        match self.who_index(who) {
            None if fast => self.player_mut().pos = to,
            None => self.player_mut().move_target = Some(to),
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                if fast {
                    e.body.pos = to;
                } else {
                    e.body.move_target = Some(to);
                }
                self.occupy(i);
            }
        }
        if let Some(c) = &mut self.fight {
            c.turn.moved += cost;
            // (A teleport between two steps: a new run.)
            if c.turn.run.last() != Some(&from) {
                c.turn.run = vec![from];
            }
            c.turn.run.push(next);
        }
        // A grappler drags the creature it holds into the tile it left.
        self.drag_grappled(who, from, next);
        // Its own thrown weapon lying there: picked up (free); characters the player plays pick up
        // everything lying there.
        self.pick_up_thrown(who, next);
        let played = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| !f.ai && f.side == Side::Party);
        if played {
            self.pick_up_at(who, next);
        }
        // Entering a readied foe's reach: its attack.
        let readied: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && f.readied && self.may_react(f) && !f.out && !f.down).map(|f| f.who).collect());
        for foe in readied {
            if !self.stands(who) {
                break;
            }
            let r = self.melee_spec(foe).map_or(1, |s| s.reach.max(1));
            let mn = self.space_n(who);
            if rules::space_dist(rules::space_anchor(next, mn), mn, self.space_anchor(foe), self.space_n(foe)) <= r && !self.chasm_apart(foe, who) {
                if let Some(spec) = self.melee_spec(foe) {
                    if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(foe)) {
                        f.reacted = true;
                        f.readied = false;
                    }
                    self.make_attack(foe, who, &spec);
                }
            }
        }
        // Coming within range of a foe's readied spell: it is cast at it.
        self.readied_spells(who, side, next);
        // Into a lasting area: Spirit Guardians, Spike Growth, a Moonbeam act.
        let space = |t: TilePos| rules::footprint(rules::space_anchor(t, n), n);
        self.areas_on_way(who, &[space(from), space(next)], true);
        // The hero onto an encounter's way off the battle map: a flight (`roadside.rs`).
        if who == Who::HERO && self.road_way_out_at(next) {
            self.roadside.stepped_out = true;
            if let Some(c) = &mut self.fight {
                c.walking.clear();
            }
        }
        true
    }

    /// Whether `who` is still in the fight, on its feet or crawling: neither down nor dead.
    fn stands(&self, who: Who) -> bool {
        self.fight.as_ref().is_some_and(|c| c.fighter(who).is_some_and(|f| !f.down && !f.out))
    }

    /// Whether `who` can go on with its walk: it stands and nothing holds it.
    fn walks_on(&self, who: Who) -> bool {
        self.stands(who) && conditions::rules(self.who_conditions(who)).speed > 0.0
    }

    /// `mover` ended a step on `at`: a foe's readied spell whose range now reaches it goes off at
    /// it (the reaction; its slot was paid when it was readied).
    fn readied_spells(&mut self, mover: Who, side: Side, at: TilePos) {
        let ready: Vec<(Who, String, u32, usize)> = self.fight.as_ref().map_or(Vec::new(), |c| {
            c.order.iter().filter(|f| f.side != side && self.may_react(f) && !f.out && !f.down).filter_map(|f| f.readied_spell.clone().map(|(s, l, k)| (f.who, s, l, k))).collect()
        });
        for (caster, id, slot, mode) in ready {
            if !self.stands(mover) {
                break;
            }
            // (In the way chosen when it was readied, `SpellPart::Mode`.)
            let Some(d) = self.project.db.spell(&id).map(|d| d.in_mode(mode).at_slot(slot)) else { continue };
            let mn = self.space_n(mover);
            let dist = rules::space_dist(self.space_anchor(caster), self.space_n(caster), rules::space_anchor(at, mn), mn);
            if dist > d.range.tiles().max(1) || self.cover(caster, mover) == Cover::Total {
                continue;
            }
            // (Its concentration broke: the spell is lost.)
            let held = self.concentration_of(caster).as_deref() == Some(&format!("ready:{id}"));
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(caster)) {
                f.readied_spell = None;
                if held {
                    f.reacted = true;
                }
            }
            if !held {
                continue;
            }
            self.end_concentration(caster);
            // (Let go where no magic works: lost.)
            if self.in_antimagic(caster) {
                let line = format!("{}: {} ({})", self.who_name(caster), crate::lang::tr(&d.name), crate::lang::tr_ui("Antimagic: no magic works here"));
                self.fight_log(line);
                continue;
            }
            let Ok((targets, point)) = self.spell_targets(caster, &d, slot, casting::CastAt::On(mover)) else { continue };
            let name = self.who_name(caster);
            self.fight_log(format!("{name}: {} ({})", crate::lang::tr(&d.name), crate::lang::tr_ui("readied")));
            self.resolve_spell(caster, &d, slot, &targets, Some(point));
        }
    }

    /// The creature `who` grapples follows it: into the tile `who` left (`from`) when it isn't
    /// next to `who`'s new tile any more.
    fn drag_grappled(&mut self, who: Who, from: TilePos, to: TilePos) {
        let Some(g) = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling) else { return };
        let n = self.space_n(who);
        if rules::space_dist(self.space_anchor(g), self.space_n(g), rules::space_anchor(to, n), n) <= 1 {
            return;
        }
        let was = self.who_space(g);
        let p = feet_spot(from, self.ts());
        match self.who_index(g) {
            None => self.player_mut().pos = p,
            Some(i) => {
                self.loaded.entities[i].body.pos = p;
                self.occupy(i);
            }
        }
        let now = self.who_space(g);
        self.areas_on_way(g, &[was, now], false);
    }

    /// The path the current fighter walks toward `target` when no tile in this turn's reach lets
    /// it attack: to the reachable tile with the shortest walk on to it (round trees, walls and
    /// fences, as the computer's characters go; the cheapest of those), only when that is nearer
    /// than where it stands and its action is still free. `None`: it can attack now, or walking
    /// up first does it, or nothing is nearer.
    pub(super) fn closer_to(&self, target: Who) -> Option<Vec<TilePos>> {
        let c = self.fight.as_ref()?;
        let me = c.current().who;
        if self.act_ready(TurnAct::Attack).is_err() || c.fighter(target).is_none_or(|f| f.side == c.current().side) {
            return None;
        }
        if self.attack_specs(me).iter().filter(|s| !s.thrown).any(|s| self.can_attack(me, target, s).is_ok()) || self.attack_spot(me, target, &c.reach).is_some() {
            return None;
        }
        // (One at the bottom of a chasm and one above: no walk brings a strike.)
        if self.chasm_apart(me, target) {
            return None;
        }
        let field = self.walk_distances(&self.who_space(target), 64, self.who_flies(me));
        let way = |p: TilePos| field.get(&p).copied().unwrap_or(i32::MAX);
        let here = self.who_tile(me);
        let (goal, _) = c.reach.iter().filter(|(p, _)| self.who_at(**p).is_none()).map(|(p, (cost, _))| (*p, (way(*p), *cost))).min_by_key(|(p, k)| (*k, *p))?;
        (way(goal) < way(here)).then(|| Self::path_to(&c.reach, here, goal)).filter(|p| !p.is_empty())
    }
}

/// A diagonal step is allowed unless both corner tiles beside it are walls (creatures never
/// block a corner). SRD 5.2.1 (*Playing on a Grid*, Corners) forbids crossing the corner of a wall
/// at all; the game allows it on purpose (thin walls drawn between tiles, the isometric view: the
/// manual's list of deliberate differences), but two walls touching at a corner can't be squeezed
/// through.
pub(in crate::runtime) fn diagonal_ok(corner_a_wall: bool, corner_b_wall: bool) -> bool {
    !(corner_a_wall && corner_b_wall)
}

/// Steps from each tile to the nearest of `goals` (8 directions, diagonals by [`diagonal_ok`]),
/// over tiles `closed` doesn't close, out to `limit` steps. The goals themselves may be closed
/// (a foe's tile).
pub(in crate::runtime) fn distance_field(goals: &[TilePos], limit: i32, closed: impl Fn(TilePos) -> bool) -> std::collections::HashMap<TilePos, i32> {
    let mut dist: std::collections::HashMap<TilePos, i32> = goals.iter().map(|g| (*g, 0)).collect();
    let mut queue: std::collections::VecDeque<TilePos> = goals.iter().copied().collect();
    while let Some(t) = queue.pop_front() {
        let d = dist[&t];
        if d >= limit {
            continue;
        }
        for s in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let n = (t.0 + s.0, t.1 + s.1);
            if dist.contains_key(&n) || closed(n) {
                continue;
            }
            if s.0 != 0 && s.1 != 0 && !diagonal_ok(closed((t.0 + s.0, t.1)), closed((t.0, t.1 + s.1))) {
                continue;
            }
            dist.insert(n, d + 1);
            queue.push_back(n);
        }
    }
    dist
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    #[test]
    fn a_path_leads_through_an_allys_tile() {
        // Start (0,0); an ally on (1,0) is passed on the way to (2,0), which may be ended on.
        let tiles = [((0, 0), (0, (0, 0))), ((2, 0), (10, (1, 0)))].into_iter().collect();
        let passed = [((1, 0), (5, (0, 0)))].into_iter().collect();
        let reach = Reach { tiles, passed };
        assert!(!reach.contains_key(&(1, 0)), "an ally's tile isn't a place to stop");
        assert_eq!(Game::path_to(&reach, (0, 0), (2, 0)), vec![(1, 0), (2, 0)]);
    }

    #[test]
    fn a_charge_is_a_straight_run_at_the_target() {
        // At (6,0), from the west: five steps, then the last four only (the first led away), then with a bend.
        let line: Vec<TilePos> = (0..=5).map(|x| (x, 0)).collect();
        assert_eq!(straight_run(&line, 1, (6, 0), 1), 25);
        assert_eq!(straight_run(&[(1, 0), (0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0)], 1, (6, 0), 1), 25);
        assert_eq!(straight_run(&[(3, 0), (4, 0), (5, 0)], 1, (6, 0), 1), 10);
        assert_eq!(straight_run(&[(5, 0)], 1, (6, 0), 1), 0, "it stood there");
        assert_eq!(straight_run(&[], 1, (6, 0), 1), 0);
        // Round a corner: only what is straight at the end counts.
        assert_eq!(straight_run(&[(5, 5), (5, 4), (5, 3), (5, 2), (5, 1)], 1, (6, 0), 1), 20);
        assert!(straight_run(&[(0, 4), (1, 4), (2, 4), (3, 3), (4, 2), (5, 1)], 1, (6, 0), 1) < 25);
        // Along the target, never nearer.
        assert_eq!(straight_run(&[(5, -1), (5, 0), (5, 1)], 1, (6, 0), 1), 0);
    }

    #[test]
    fn diagonals_are_blocked_only_between_two_walls() {
        assert!(diagonal_ok(false, false) && diagonal_ok(true, false) && diagonal_ok(false, true));
        assert!(!diagonal_ok(true, true));
    }

    #[test]
    fn the_distance_field_walks_round_a_wall() {
        // A wall from (2,-3) to (2,3) between the goal (0,0) and (4,0): the way round it is longer
        // than the straight line.
        let wall = |t: TilePos| t.0 == 2 && (-3..=3).contains(&t.1);
        let d = distance_field(&[(0, 0)], 40, wall);
        assert_eq!(d.get(&(1, 0)), Some(&1));
        assert!(!d.contains_key(&(2, 0)), "a wall tile has no distance");
        assert_eq!(d.get(&(4, 0)), Some(&8), "round the end of the wall: 4 up, 4 down");
        assert_eq!(distance_field(&[(0, 0)], 3, wall).get(&(4, 0)), None, "beyond the limit");
    }
}
