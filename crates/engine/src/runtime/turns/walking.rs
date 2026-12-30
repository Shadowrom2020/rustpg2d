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
    /// The landings of long jumps: the tiles walked between the tile before it (above) and the jump, a run-up made for it
    /// (none: jumped straight from that tile).
    pub leaps: std::collections::BTreeMap<TilePos, Vec<TilePos>>,
}

impl std::ops::Deref for Reach {
    type Target = std::collections::BTreeMap<TilePos, (u32, TilePos)>;
    fn deref(&self) -> &Self::Target {
        &self.tiles
    }
}

/// The tiles walked straight at a gap that make a run-up (SRD 5.2.1, *Long Jump*: 10 feet on foot immediately before).
const RUN_UP: i32 = 2;

/// How many tiles the end of `run` (tiles one after the other, the last one where the walker stands) goes straight along `d`.
fn run_along(run: &[TilePos], d: (i32, i32)) -> i32 {
    run.windows(2).rev().take_while(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1) == d).count() as i32
}

/// How a creature jumps gaps ([`Game::leaper`]): the score its long jump goes by, how many times as far (*Jump*), the feet it
/// moves in a turn.
pub(super) struct Leaper {
    score: i32,
    times: f32,
    speed: u32,
}

/// Whether a long jump by `score`, `times` as far, clears a gap of `gap` tiles, with the 10-ft run-up or from standing.
fn clears(score: i32, times: f32, gap: u32, run_up: bool) -> bool {
    gap * rules::FEET_PER_TILE <= (crate::runtime::movement::long_jump_ft(score, run_up) as f32 * times) as u32
}

impl Reach {
    /// The tiles whose way jumps over a gap (the overlay marks them).
    pub fn jumped(&self) -> std::collections::BTreeSet<TilePos> {
        let mut over: std::collections::BTreeSet<TilePos> = self.leaps.keys().copied().collect();
        if over.is_empty() {
            return over;
        }
        // (By their cost: the tile before one is always cheaper.)
        let mut all: Vec<(u32, TilePos, TilePos)> = self.tiles.iter().chain(&self.passed).map(|(t, (cost, prev))| (*cost, *t, *prev)).collect();
        all.sort_unstable();
        for (_, t, prev) in all {
            if over.contains(&prev) {
                over.insert(t);
            }
        }
        over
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

    /// Walking distances (steps) to `goals` over the terrain (creatures don't block, gaps aren't jumped), out to
    /// `limit` steps.
    pub(in crate::runtime) fn walk_distances(&self, goals: &[TilePos], limit: i32, fly: bool) -> std::collections::HashMap<TilePos, i32> {
        distance_field(goals, limit, |t| self.closed_for(t, fly), |_| Vec::new())
    }

    /// [`Game::walk_distances`] as `who` goes, turn after turn: a flier over everything low, a walker also by the long jumps
    /// it can make in a turn ([`Game::reachable`]'s rule), counted from where their run-up begins. The way round trees, walls
    /// and gaps to a foe, and whether there is one.
    pub(in crate::runtime) fn way_distances(&self, who: Who, goals: &[TilePos], limit: i32) -> std::collections::HashMap<TilePos, i32> {
        let fly = self.who_flies(who);
        let leaper = self.leaper(who, fly);
        distance_field(goals, limit, |t| self.closed_for(t, fly), |t| leaper.as_ref().map_or(Vec::new(), |l| self.leaps_onto(who, l, t)))
    }

    /// How `who` jumps gaps on its long way; None = it doesn't (a flier, a creature bigger than one tile), or this map has none.
    pub(super) fn leaper(&self, who: Who, fly: bool) -> Option<Leaper> {
        let gaps = !self.loaded.chasms.is_empty() || self.loaded.map.zones.iter().any(|z| matches!(z.kind, crate::map::ZoneKind::Drop { .. }));
        // (What holds it now, a net, a grapple, passes: its speed without that.)
        (gaps && !fly && self.space_n(who) == 1).then(|| Leaper { score: self.who_jump_score(who), times: self.who_jump_times(who), speed: self.who_speed(who).max(self.who_base_speed(who)) })
    }

    /// A gap's tile in a fight: a pit, a ledge's edge or a chasm.
    fn is_drop(&self, t: TilePos) -> bool {
        self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_DROP) || self.chasm_at(t).is_some()
    }

    /// The gap a jump from `edge` along `d` crosses: its tiles and the tile past them; None = no gap there, or something thin
    /// stands across the jump (as outside fights).
    fn gap_from(&self, edge: TilePos, d: (i32, i32)) -> Option<(u32, TilePos)> {
        let at = |k: i32| (edge.0 + d.0 * k, edge.1 + d.1 * k);
        let first = at(1);
        if !self.is_drop(first) || (self.tile_solid(first.0, first.1) && self.chasm_at(first).is_none()) {
            return None;
        }
        let (gap, land) = crate::runtime::movement::gap_along(first, d, 8, |t| self.is_drop(t));
        (!(0..=gap).any(|k| self.loaded.occupancy.step_cut(at(k), at(k + 1)))).then_some((gap as u32, land))
    }

    /// The jumps of `who` that land on `land`, within one turn's movement: the tile each begins on (the edge from standing, else
    /// the start of its run-up) and its steps.
    pub(super) fn leaps_onto(&self, who: Who, l: &Leaper, land: TilePos) -> Vec<(TilePos, i32)> {
        let mut out = Vec::new();
        for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if !self.is_drop((land.0 - d.0, land.1 - d.1)) {
                continue;
            }
            let (_, edge) = crate::runtime::movement::gap_along((land.0 - d.0, land.1 - d.1), (-d.0, -d.1), 8, |t| self.is_drop(t));
            if self.closed_for(edge, false) {
                continue;
            }
            let Some((gap, _)) = self.gap_from(edge, d).filter(|g| g.1 == land) else { continue };
            let jump = (gap + 1) * rules::FEET_PER_TILE;
            if clears(l.score, l.times, gap, false) {
                if jump <= l.speed {
                    out.push((edge, gap as i32 + 1));
                }
                continue;
            }
            let back = |k: i32| (edge.0 - d.0 * k, edge.1 - d.1 * k);
            if !clears(l.score, l.times, gap, true) || (1..=RUN_UP).any(|k| self.closed_for(back(k), false)) {
                continue;
            }
            let run: u32 = (0..RUN_UP).map(|k| rules::step_cost(self.difficult_at(back(k)) || self.area_difficult(back(k), who))).sum();
            if run + jump <= l.speed {
                out.push((back(RUN_UP), RUN_UP + gap as i32 + 1));
            }
        }
        out
    }

    /// How `me` passes through the space of `other` (on `side`; SRD 5.2.1, *Moving around Other Creatures*): not at all (None), or
    /// whether it is Difficult Terrain. Passed are an ally, an Incapacitated or a Tiny creature and one two sizes larger or
    /// smaller; all but an ally's and a Tiny creature's are Difficult Terrain. (Halfling Nimbleness: also any larger creature's.)
    fn passing(&self, me: (Who, Side), other: Who, side: Side) -> Option<bool> {
        let (mine, its) = (self.who_size(me.0), self.who_size(other));
        if side == me.1 || its == crate::srd::statblock::Size::Tiny {
            return Some(false);
        }
        let nimble = || its > mine && self.who_traits(me.0).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::Nimble));
        ((mine as i32 - its as i32).abs() >= 2 || !conditions::can_act(self.who_conditions(other)) || nimble()).then_some(true)
    }

    /// What entering `space` costs `me` (SRD 5.2.1): 5 feet, double on Difficult Terrain: such ground under any of its tiles, an
    /// opening one size smaller (`squeezed`), or another's space ([`Game::passing`]); None = someone there stops it.
    /// `fighters`: the others' tiles ([`Game::fighter_tiles`]); `rough_auras`: [`Game::aura_rough`]. For the reach and the walk's payment both.
    fn entering_cost(&self, me: (Who, Side), space: &[TilePos], squeezed: bool, fighters: &[(Who, Side, TilePos)], rough_auras: &std::collections::HashSet<TilePos>) -> Option<u32> {
        let mut rough = squeezed;
        for (w, s, _) in fighters.iter().filter(|(_, _, p)| space.contains(p)) {
            rough |= self.passing(me, *w, *s)?;
        }
        Some(rules::step_cost(rough || space.iter().any(|p| self.difficult_at(*p) || self.area_difficult(*p, me.0) || rough_auras.contains(p))))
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
            return Reach { tiles: out.into_iter().collect(), ..Default::default() };
        }
        let n = self.space_n(who);
        let fighters = self.fighter_tiles(who);
        let fly = self.who_flies(who);
        // Frightened: no step closer to the source of its fear while it sees it.
        let fear = self.fear_in_sight(who).map(|s| {
            let (at, sn) = (self.space_anchor(s), self.space_n(s));
            (at, sn, rules::space_dist(rules::space_anchor(start, n), n, at, sn))
        });
        // Long jumps over pits and ledges' edges (walkers of one tile): STR feet after a run-up of 10 ft straight at the gap,
        // half from standing; each foot jumped costs one. The run-up is walked as part of the way (also when a shorter walk
        // leads to the edge), or was just walked this turn. (A chasm too: jumped as a gap, never walked into.)
        let jumper = (!fly && n == 1).then(|| (self.who_jump_score(who), self.who_jump_times(who)));
        let ran: &[TilePos] = if c.turn.run.last() == Some(&start) { &c.turn.run } else { &[] };
        let mut leaps: std::collections::BTreeMap<TilePos, Vec<TilePos>> = Default::default();
        let kept_in = self.area_keeps_out(start, who);
        let rough_auras = self.aura_rough(who);
        // Whether it may be on `f` at all, for the ground, its fear and what keeps it out: the space it takes there, and squeezed.
        let may_be_on = |f: TilePos| {
            let (space, squeezed) = self.space_for(f, n, fly)?;
            if fear.is_some_and(|(at, sn, d0)| rules::space_dist(rules::space_anchor(f, n), n, at, sn) < d0) {
                return None;
            }
            // (Antilife Shell: not into the area that keeps it out, unless it stood in it already.)
            (kept_in || !space.iter().any(|p| self.area_keeps_out(*p, who))).then_some((space, squeezed))
        };
        // What the step from `t` along `d` costs; None = it can't be made.
        let step = |t: TilePos, d: (i32, i32)| {
            let f = (t.0 + d.0, t.1 + d.1);
            let (space, squeezed) = may_be_on(f)?;
            // A diagonal step, unless both corners are walls (no squeezing through).
            if n == 1 && d.0 != 0 && d.1 != 0 && !diagonal_ok(self.closed_for((t.0 + d.0, t.1), fly), self.closed_for((t.0, t.1 + d.1), fly)) {
                return None;
            }
            self.entering_cost((who, me.side), &space, squeezed, &fighters, &rough_auras)
        };
        // The jump from `edge` along `d`: the gap's tiles and where it lands; None = no gap there, or nowhere to land.
        let gap_at = |edge: TilePos, d: (i32, i32)| {
            let (gap, land) = self.gap_from(edge, d).filter(|(_, land)| !fighters.iter().any(|(_, _, p)| p == land))?;
            may_be_on(land).map(|_| (gap, land))
        };
        out.insert(start, (0, start));
        let mut open = std::collections::BinaryHeap::new();
        open.push(std::cmp::Reverse((0u32, start)));
        while let Some(std::cmp::Reverse((cost, t))) = open.pop() {
            if out.get(&t).is_some_and(|(c, _)| *c < cost) {
                continue;
            }
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let f = (t.0 + d.0, t.1 + d.1);
                let Some(nc) = step(t, d).map(|s| cost + s).filter(|nc| *nc <= left) else { continue };
                // (Of ways as short as one another to a gap's edge the one straight at it: walked, it is the run-up.)
                let at_gap = || jumper.is_some() && (d.0 == 0 || d.1 == 0) && (1..=RUN_UP).any(|k| self.is_drop((f.0 + d.0 * k, f.1 + d.1 * k)));
                if out.get(&f).is_none_or(|(c, _)| nc < *c || (nc == *c && f != start && at_gap())) {
                    out.insert(f, (nc, t));
                    leaps.remove(&f);
                    open.push(std::cmp::Reverse((nc, f)));
                }
            }
            let Some((score, times)) = jumper else { continue };
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                // From here after `k` tiles straight at the gap: at once (standing, or with the run-up just walked), or after
                // as much of a run-up as is still wanting.
                let done = if t == start { run_along(ran, d).min(RUN_UP) } else { 0 };
                let mut edge = t;
                let mut at_edge = cost;
                let mut way = Vec::new();
                for k in 0..=RUN_UP - done {
                    if k > 0 {
                        let Some(c) = step(edge, d).map(|s| at_edge + s).filter(|c| *c <= left) else { break };
                        edge = (edge.0 + d.0, edge.1 + d.1);
                        at_edge = c;
                        way.push(edge);
                    }
                    let run_up = done + k >= RUN_UP;
                    // (One tile of it helps nothing: a standing jump, looked at from that tile itself.)
                    if k > 0 && !run_up {
                        continue;
                    }
                    let Some((gap, land)) = gap_at(edge, d) else { continue };
                    let nc = at_edge + (gap + 1) * rules::FEET_PER_TILE;
                    if clears(score, times, gap, run_up) && nc <= left && out.get(&land).is_none_or(|(c, _)| nc < *c) {
                        out.insert(land, (nc, t));
                        leaps.insert(land, way.clone());
                        open.push(std::cmp::Reverse((nc, land)));
                    }
                }
            }
        }
        // Spaces with someone on them can be passed, not ended on (kept for the paths through them).
        let (tiles, passed) = out.into_iter().partition(|(f, _)| *f == start || self.space_for(*f, n, fly).is_none_or(|(space, _)| !fighters.iter().any(|(_, _, p)| space.contains(p))));
        Reach { tiles, passed, leaps }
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

    /// A path from the reach map (excludes the start), also through allies' tiles and by the run-ups of its jumps.
    pub(in crate::runtime) fn path_to(reach: &Reach, start: TilePos, goal: TilePos) -> Vec<TilePos> {
        let mut path = Vec::new();
        let mut t = goal;
        let mut hops = 0;
        while t != start {
            // (A reach map of another start tile leads nowhere: no path.)
            hops += 1;
            if hops > reach.tiles.len() + reach.passed.len() {
                return Vec::new();
            }
            path.push(t);
            path.extend(reach.leaps.get(&t).into_iter().flatten().rev());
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
                for goal in reach.keys().filter(|t| rules::space_dist(rules::space_anchor(**t, n), n, at, sn) <= spec.reach.max(1) && !self.spaces_walled_off((rules::space_anchor(**t, n), n), (at, sn))) {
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
        let cost = if span > 1 {
            span as u32 * rules::FEET_PER_TILE
        } else {
            // (As the reach counted it; someone who stepped in the way meanwhile stops nobody halfway.)
            let (space, squeezed) = self.space_for(next, self.space_n(who), self.who_flies(who)).unwrap_or((vec![next], false));
            self.entering_cost((who, side), &space, squeezed, &self.fighter_tiles(who), &self.aura_rough(who)).unwrap_or(rules::step_cost(true))
        };
        if span > 1 {
            let name = self.who_name(who);
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("jumps across")));
        }
        let disengaged = self.fight.as_ref().is_some_and(|c| c.turn.disengaged);
        // Leaving a foe's reach without Disengage: its opportunity attack (a reaction).
        if !disengaged {
            // (Not the creature it drags along: it comes with it.)
            let dragged = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling);
            let foes: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && !f.out && !f.down && self.may_react(f) && Some(f.who) != dragged && !self.apart(f.who)).map(|f| f.who).collect());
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
                if near(from) && !near(next) && self.can_strike_leaving(foe) && !self.chasm_apart(foe, who) && !self.spaces_walled_off((fa, fnn), (rules::space_anchor(from, mn), mn)) {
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
                c.then_door = None;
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
        let readied: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && f.readied && self.may_react(f) && !f.out && !f.down && !self.apart(f.who)).map(|f| f.who).collect());
        for foe in readied {
            if !self.stands(who) {
                break;
            }
            let r = self.melee_spec(foe).map_or(1, |s| s.reach.max(1));
            let mn = self.space_n(who);
            let (fa, fnn) = (self.space_anchor(foe), self.space_n(foe));
            if rules::space_dist(rules::space_anchor(next, mn), mn, fa, fnn) <= r && !self.chasm_apart(foe, who) && !self.spaces_walled_off((fa, fnn), (rules::space_anchor(next, mn), mn)) {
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
            c.order.iter().filter(|f| f.side != side && self.may_react(f) && !f.out && !f.down && !self.apart(f.who)).filter_map(|f| f.readied_spell.clone().map(|(s, l, k)| (f.who, s, l, k))).collect()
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
        if self.plain_specs(me).iter().any(|s| self.can_attack(me, target, s).is_ok()) || self.attack_spot(me, target, &c.reach).is_some() {
            return None;
        }
        // (One at the bottom of a chasm and one above: no walk brings a strike.)
        if self.chasm_apart(me, target) {
            return None;
        }
        let field = self.way_distances(me, &self.who_space(target), 64);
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
/// (a foe's tile). `leaps`: the jumps that land on a tile, where each begins and the steps it takes; none lands on a goal
/// (a creature stands there).
pub(in crate::runtime) fn distance_field(goals: &[TilePos], limit: i32, closed: impl Fn(TilePos) -> bool, leaps: impl Fn(TilePos) -> Vec<(TilePos, i32)>) -> std::collections::HashMap<TilePos, i32> {
    let mut dist: std::collections::HashMap<TilePos, i32> = goals.iter().map(|g| (*g, 0)).collect();
    // (The tiles found at each distance: without jumps a plain search ring by ring.)
    let mut rings: Vec<Vec<TilePos>> = vec![Vec::new(); limit.max(0) as usize + 1];
    rings[0] = goals.to_vec();
    for d in 0..limit {
        for t in std::mem::take(&mut rings[d as usize]) {
            // (Found again nearer meanwhile.)
            if dist[&t] < d {
                continue;
            }
            if d > 0 {
                for (from, steps) in leaps(t) {
                    let to = d + steps;
                    if to <= limit && dist.get(&from).is_none_or(|k| to < *k) {
                        dist.insert(from, to);
                        rings[to as usize].push(from);
                    }
                }
            }
            for s in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let n = (t.0 + s.0, t.1 + s.1);
                if dist.get(&n).is_some_and(|k| *k <= d + 1) || closed(n) {
                    continue;
                }
                if s.0 != 0 && s.1 != 0 && !diagonal_ok(closed((t.0 + s.0, t.1)), closed((t.0, t.1 + s.1))) {
                    continue;
                }
                dist.insert(n, d + 1);
                rings[d as usize + 1].push(n);
            }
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
        let reach = Reach { tiles, passed, ..Default::default() };
        assert!(!reach.contains_key(&(1, 0)), "an ally's tile isn't a place to stop");
        assert_eq!(Game::path_to(&reach, (0, 0), (2, 0)), vec![(1, 0), (2, 0)]);
    }

    #[test]
    fn a_path_walks_the_run_up_of_its_jump() {
        // From (2,0) back to (0,0), the run-up over (1,0) to the edge (2,0) again, over (3,0) and (4,0) to (5,0) and on.
        let tiles = [((2, 0), (0, (2, 0))), ((1, 0), (5, (2, 0))), ((0, 0), (10, (1, 0))), ((5, 0), (35, (0, 0))), ((6, 0), (40, (5, 0)))].into_iter().collect();
        let reach = Reach { tiles, leaps: [((5, 0), vec![(1, 0), (2, 0)])].into_iter().collect(), ..Default::default() };
        assert_eq!(Game::path_to(&reach, (2, 0), (6, 0)), vec![(1, 0), (0, 0), (1, 0), (2, 0), (5, 0), (6, 0)]);
        assert_eq!(reach.jumped().into_iter().collect::<Vec<_>>(), vec![(5, 0), (6, 0)]);
    }

    #[test]
    fn a_run_up_is_straight_and_unbroken() {
        assert_eq!(run_along(&[(0, 0), (1, 0), (2, 0), (3, 0)], (1, 0)), 3);
        assert_eq!(run_along(&[(0, 1), (1, 0), (2, 0)], (1, 0)), 1, "a diagonal step doesn't count");
        assert_eq!(run_along(&[(0, 0), (1, 0), (2, 0)], (0, 1)), 0, "another way");
        assert_eq!(run_along(&[(0, 0), (1, 0), (4, 0)], (1, 0)), 0, "a landing");
        assert_eq!(run_along(&[(3, 0)], (1, 0)) + run_along(&[], (1, 0)), 0);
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
        let d = distance_field(&[(0, 0)], 40, wall, |_| Vec::new());
        assert_eq!(d.get(&(1, 0)), Some(&1));
        assert!(!d.contains_key(&(2, 0)), "a wall tile has no distance");
        assert_eq!(d.get(&(4, 0)), Some(&8), "round the end of the wall: 4 up, 4 down");
        assert_eq!(distance_field(&[(0, 0)], 3, wall, |_| Vec::new()).get(&(4, 0)), None, "beyond the limit");
    }

    #[test]
    fn the_distance_field_goes_by_a_jump_from_where_its_run_up_begins() {
        // A gap on x 3 and 4 right across: jumped onto (2,y) after a run-up that begins at (7,y), five steps.
        let gap = |t: TilePos| (3..=4).contains(&t.0) || t.1.abs() > 2;
        let leaps = |t: TilePos| if t.0 == 2 && !gap(t) { vec![((7, t.1), 5)] } else { Vec::new() };
        let d = distance_field(&[(0, 0)], 40, gap, leaps);
        assert_eq!((d.get(&(2, 0)), d.get(&(7, 0)), d.get(&(5, 0)), d.get(&(9, 0))), (Some(&2), Some(&7), Some(&9), Some(&9)), "from the edge back to the run-up first");
        assert!(!d.contains_key(&(3, 0)));
        assert_eq!(distance_field(&[(0, 0)], 40, gap, |_| Vec::new()).get(&(7, 0)), None, "one who can't jump");
        let d = distance_field(&[(2, 0)], 40, gap, leaps);
        assert_eq!((d.get(&(7, 1)), d.get(&(7, 0))), (Some(&6), Some(&7)), "never onto the goal itself: beside it");
    }
}
