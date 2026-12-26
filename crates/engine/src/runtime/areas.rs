//! Lasting spell areas (0.32, the SRD's Fog Cloud, Darkness, Spirit Guardians, Moonbeam, Spike
//! Growth, Silence, walls): a spell's `SpellPart::Lasting` keeps its area on the map for the
//! spell's duration (its concentration, while the hero stays on the map; not saved). They act in
//! fights by rounds and while exploring every six seconds:
//! - **obscured** and **dark** tiles hide who stands in them (`tile_obscured`), darkness from
//!   darkvision too;
//! - **difficult** tiles cost double (`difficult_for`), for the caster's foes only with
//!   `foes_only`;
//! - **repeat**: the spell's save, damage and condition act again on a creature that starts its
//!   turn inside or enters (once a turn), with `per_tile` on every tile it moves in it; **turn end** (Flaming
//!   Sphere): on one that ends its turn there, and it **rolls** into a creature with the caster's bonus action;
//! - **silence**: no spell with a verbal component is cast inside;
//! - **walls** stop walking and sight (the tiles become solid while it stands);
//! - a **ward** (Globe of Invulnerability) keeps spells up to its level cast from outside from having an effect
//!   on anyone inside, **antimagic** (Antimagic Field) every spell, and no one casts inside it;
//! - **keep out** (Antilife Shell): the creatures it hinders can't step into it in a fight;
//! - a spell-made **object** (0.42): a prop's model on each of its tiles (`prop`), a **cage** round a tile whose
//!   bars stop walking and flying both ways (Forcecage), a **passable** wall that harms who passes (Prismatic
//!   Wall), a wall that **moves** away from the caster each round sweeping creatures along (Tsunami). The objects
//!   are decorations added to the loaded map, never saved: a game loaded is without them, as with every area.

use gfx::prelude::*;

use super::turns::Side;
use super::who::Who;
use super::Game;
use crate::grid::feet_tile;
use crate::path::TilePos;
use crate::skills::{Lasting, SpellDef};

/// A lasting area on the map.
pub(super) struct LiveArea {
    pub spell: String,
    pub slot: u32,
    pub source: String,
    pub caster: Who,
    pub effect: Lasting,
    /// Its tiles (a following area: around the caster, `radius` tiles).
    pub tiles: Vec<TilePos>,
    pub radius: i32,
    /// Seconds left.
    pub left: f32,
    pub map: String,
    /// Who it acted on this turn (once a turn).
    pub hit: Vec<Who>,
    /// A wall's tiles and what they were (solid, stopping shots), back when it falls.
    pub walls: Vec<(usize, bool, bool, bool)>,
    /// Seconds to its next tick outside fights.
    pub tick: f32,
    /// The aimed tile (a cage's middle).
    pub center: TilePos,
    /// The decorations its object added to the loaded map (`Lasting::prop`), by index.
    pub decor: Vec<usize>,
    /// The creature types the spell (in the mode it was cast in) is for: types and `not` (`SpellDef::only_for`).
    pub only: Option<(Vec<String>, bool)>,
    /// Which way a moving wall goes (a tile step away from the caster).
    pub dir: (i32, i32),
}

impl Game {
    /// A spell's lasting area starts (cast at `point`, or around the caster).
    pub(super) fn start_area(&mut self, caster: Who, d: &SpellDef, slot: u32, point: Option<TilePos>, effect: &Lasting, seconds: f32) {
        let source = self.spell_source(caster, d);
        // (Cast outside a fight: around the caster, a wall two tiles ahead of it.)
        let at = point.unwrap_or_else(|| {
            let t = self.who_tile(caster);
            if !effect.wall {
                return t;
            }
            let f = self.body(caster).unwrap_or(self.player()).facing;
            let (dx, dy) = f.dir();
            (t.0 + dx.round() as i32 * 2, t.1 + dy.round() as i32 * 2)
        });
        // (Flaming Sphere: in an unoccupied space; aimed at a creature, the free one beside it nearest the caster.)
        let at = if effect.rolls > 0 && !self.hop_free(at) {
            let from = self.who_tile(caster);
            self.circle_tiles(at, 1).into_iter().filter(|t| self.hop_free(*t)).min_by_key(|t| (t.0 - from.0).pow(2) + (t.1 - from.1).pow(2)).unwrap_or(at)
        } else {
            at
        };
        let radius = (effect.feet / 5) as i32;
        let mut tiles = if effect.cage {
            // (Forcecage: the bars round the aimed tile; whoever stands where they come down is pushed out.)
            let ring: Vec<TilePos> = self.circle_tiles(at, 1).into_iter().filter(|t| *t != at).collect();
            for t in &ring {
                if let Some(w) = self.who_at(*t) {
                    self.force_move(w, at, 1, false, super::chasms::Edge::Chasms);
                }
            }
            ring.into_iter().filter(|t| self.who_at(*t).is_none() && !self.tile_solid(t.0, t.1)).collect()
        } else if effect.wall {
            let len = (effect.feet / 5).max(2) as i32;
            if effect.passable && !effect.later {
                // (Blades, fire, thorns: also where somebody stands.)
                self.wall_line(caster, at, len).into_iter().filter(|t| !self.tile_solid(t.0, t.1)).collect()
            } else {
                self.wall_tiles(caster, at, len)
            }
        } else if d.area.is_some() && !effect.follows {
            self.area_tiles(caster, d, at)
        } else {
            self.circle_tiles(at, radius.max(1))
        };
        tiles.sort();
        tiles.dedup();
        // (A wall: its tiles stop walking and sight while it stands; a cage's walking alone.)
        let walls = self.raise_walls(&tiles, effect);
        let map = self.loaded.map.name.clone();
        // (Cast again: the earlier wall or object of this caster's spell is gone.)
        while let Some(k) = self.areas.iter().position(|a| a.source == source && (!a.walls.is_empty() || !a.decor.is_empty())) {
            self.end_area(k);
        }
        let decor = self.place_area_object(&effect.prop, &tiles);
        // (An instantaneous spell's: until the end of the caster's next turn, Ice Storm's hail; `areas_turn_over`.)
        let left = if d.duration_rounds == 0 { crate::srd::conditions::THROUGH_NEXT_TURN } else { seconds };
        let from = self.who_tile(caster);
        let dir = ((at.0 - from.0).signum(), (at.1 - from.1).signum());
        let dir = if dir == (0, 0) { (1, 0) } else { dir };
        let only = d.only_for().map(|(t, n)| (t.to_vec(), n));
        self.areas.push(LiveArea { spell: d.id.clone(), slot, source, caster, effect: effect.clone(), tiles, radius, left, map, hit: Vec::new(), walls, tick: crate::srd::conditions::ROUND, center: at, decor, only, dir });
    }

    /// `who`'s turn in a fight is over: its areas that lasted through that turn (less than a round left) are gone.
    pub(super) fn areas_turn_over(&mut self, who: Who) {
        while let Some(k) = self.areas.iter().position(|a| a.caster == who && a.left < crate::srd::conditions::ROUND - 1e-3) {
            self.end_area(k);
        }
    }

    /// `who` ends its turn (in a fight): the areas that act then (`Lasting::turn_end`: Flaming Sphere) on whom they reach.
    pub(super) fn areas_turn_end(&mut self, who: Who) {
        let space = self.who_space(who);
        for k in 0..self.areas.len() {
            if k < self.areas.len() && self.areas[k].effect.turn_end && self.areas[k].map == self.loaded.map.name && self.area_touches(k, who) && self.area_now(k).iter().any(|t| space.contains(t)) {
                self.area_acts(k, who);
            }
        }
    }

    /// Where the rolling area of `source` goes when it is moved towards `to` (`Lasting::rolls`: Flaming Sphere): the tile it
    /// stops on, before a wall or in the space of the first creature in its way, and that creature.
    pub(super) fn roll_way(&self, source: &str, to: TilePos) -> Result<(TilePos, Option<Who>), &'static str> {
        let a = self.areas.iter().find(|a| a.source == source && a.effect.rolls > 0 && a.map == self.loaded.map.name).ok_or("It is gone")?;
        let from = a.center;
        let d = (to.0 - from.0, to.1 - from.1);
        let n = d.0.abs().max(d.1.abs());
        if n == 0 {
            return Err("It is there already");
        }
        if n > (a.effect.rolls / 5) as i32 {
            return Err("Out of range");
        }
        let mut at = from;
        for k in 1..=n {
            let step = |v: i32| (v as f32 * k as f32 / n as f32).round() as i32;
            let t = (from.0 + step(d.0), from.1 + step(d.1));
            if let Some(w) = self.who_at(t) {
                return Ok((t, Some(w)));
            }
            if !self.hop_free(t) {
                break;
            }
            at = t;
        }
        if at == from { Err("Something is in its way") } else { Ok((at, None)) }
    }

    /// The rolling area of `source` is moved to tile `to`.
    pub(super) fn roll_area(&mut self, source: &str, to: TilePos) {
        let Some(k) = self.areas.iter().position(|a| a.source == source && a.effect.rolls > 0) else { return };
        let tiles = self.circle_tiles(to, self.areas[k].radius.max(1));
        let a = &mut self.areas[k];
        (a.center, a.tiles) = (to, tiles);
    }

    /// The rolling areas on this map (a ball of fire): the tile each is on and its picture (its spell's bolt).
    pub(super) fn rolling_areas(&self) -> impl Iterator<Item = (TilePos, Option<crate::defs::TextureRef>)> + '_ {
        self.areas.iter().filter(|a| a.effect.rolls > 0 && a.map == self.loaded.map.name).map(|a| (a.center, self.project.db.spell(&a.spell).and_then(|d| d.visual.projectile.clone())))
    }

    /// Makes `tiles` stop walking and sight (a wall), walking alone (a cage), or nothing (a passable wall, any
    /// other area): what they were, to be put back when it falls.
    fn raise_walls(&mut self, tiles: &[TilePos], effect: &Lasting) -> Vec<(usize, bool, bool, bool)> {
        let mut walls = Vec::new();
        if !(effect.wall && !effect.passable) && !effect.cage {
            return walls;
        }
        let w = self.loaded.map.width;
        for t in tiles {
            if !self.loaded.map.in_bounds(t.0, t.1) {
                continue;
            }
            let k = (t.1 as u32 * w + t.0 as u32) as usize;
            let (Some(s), Some(h), Some(wl)) = (self.loaded.solid.get(k).copied(), self.loaded.shot.get(k).copied(), self.loaded.walls.get(k).copied()) else { continue };
            walls.push((k, s, h, wl));
            self.loaded.solid[k] = true;
            if !effect.cage {
                self.loaded.shot[k] = true;
                self.loaded.walls[k] = true;
            }
        }
        walls
    }

    /// Puts the walls' tiles back as they were.
    fn lower_walls(&mut self, walls: Vec<(usize, bool, bool, bool)>) {
        for (i, s, h, w) in walls {
            if let Some(x) = self.loaded.solid.get_mut(i) {
                *x = s;
            }
            if let Some(x) = self.loaded.walls.get_mut(i) {
                *x = w;
            }
            if let Some(y) = self.loaded.shot.get_mut(i) {
                *y = h;
            }
        }
    }

    /// The spell-made object's look (`Lasting::prop`): a decoration of the prop on each tile, added to the loaded
    /// map (never saved); their indices.
    fn place_area_object(&mut self, prop: &str, tiles: &[TilePos]) -> Vec<usize> {
        if prop.is_empty() || self.project.db.prop(prop).is_none() {
            return Vec::new();
        }
        let ts = self.ts();
        let m = &mut self.loaded.map;
        let def = match m.decor_defs.iter().position(|p| p == prop) {
            Some(k) => k,
            None => {
                m.decor_defs.push(prop.to_string());
                self.loaded.decor_looks.push(crate::decor::DecorLook::of(&self.project.db, prop, 0));
                m.decor_defs.len() - 1
            }
        };
        let mut out = Vec::new();
        let (mw, mh) = (m.width as i32, m.height as i32);
        for t in tiles.iter().filter(|t| t.0 >= 0 && t.1 >= 0 && t.0 < mw && t.1 < mh) {
            let (x, y) = ((t.0 as f32 * ts + ts / 2.0) as i32, (t.1 as f32 * ts + ts - 1.0) as i32);
            out.push(m.decor.len());
            m.decor.push(crate::decor::Decor { def: def as u16, x, y, flip: false, state: 0, layer: crate::decor::DecorLayer::Sorted, angle: 0 });
        }
        self.loaded.decor_index = crate::decor::DecorIndex::build(&m.decor, m.width, m.height);
        out
    }

    /// Takes a spell-made object's decorations off the loaded map again (the other objects' indices follow).
    fn remove_area_object(&mut self, mut decor: Vec<usize>) {
        if decor.is_empty() {
            return;
        }
        decor.sort_unstable_by(|a, b| b.cmp(a));
        for &i in &decor {
            if i < self.loaded.map.decor.len() {
                self.loaded.map.decor.remove(i);
            }
            for a in &mut self.areas {
                for j in &mut a.decor {
                    if *j > i {
                        *j -= 1;
                    }
                }
            }
        }
        let m = &self.loaded.map;
        self.loaded.decor_index = crate::decor::DecorIndex::build(&m.decor, m.width, m.height);
    }

    /// The cage (`Lasting::cage`) `who` stands in: the area's index.
    pub(super) fn caged(&self, who: Who) -> Option<usize> {
        let t = self.who_tile(who);
        (0..self.areas.len()).find(|&k| self.areas[k].effect.cage && self.areas[k].map == self.loaded.map.name && self.areas[k].center == t)
    }

    /// Whether a cage's bars stand on tile `t` (fliers don't pass them either).
    pub(super) fn cage_bars_at(&self, t: TilePos) -> bool {
        self.areas.iter().any(|a| a.effect.cage && a.map == self.loaded.map.name && a.tiles.contains(&t))
    }

    /// `who`, caged, teleports to `to` (Misty Step, Teleport): out of the cage only with a Charisma saving throw
    /// against its caster's spell save DC (Forcecage). Whether it may go.
    pub(super) fn cage_lets_go(&mut self, who: Who, to: TilePos) -> bool {
        let Some(k) = self.caged(who) else { return true };
        if self.areas[k].center == to {
            return true;
        }
        let (caster, spell) = (self.areas[k].caster, self.areas[k].spell.clone());
        let dc = self.spell_dc(caster);
        let rec = self.who_check(who, "cha", dc, true);
        let ok = rec.as_ref().is_some_and(|r| r.success == Some(true));
        let name = self.who_name(who);
        let by = self.project.db.spell(&spell).map_or(spell.clone(), |d| crate::lang::tr(&d.name));
        let line = format!("{name}: {by}, {} {}/{dc} {}", crate::srd::Ability::Cha.shown(), rec.as_ref().map_or(0, |r| r.total), crate::lang::tr_ui(if ok { "saved" } else { "failed" }));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        ok
    }

    /// The caster's turn starts: its moving walls (`Lasting::moves`: Tsunami) go on, sweeping the creatures in their
    /// way to their far side; the wall's parts act on those again.
    pub(super) fn areas_move(&mut self, caster: Who) {
        for k in 0..self.areas.len() {
            let a = &self.areas[k];
            if a.caster != caster || a.effect.moves == 0 || a.map != self.loaded.map.name {
                continue;
            }
            let (n, dir) = ((a.effect.moves / 5).max(1) as i32, a.dir);
            let old = a.tiles.clone();
            let walls = std::mem::take(&mut self.areas[k].walls);
            self.lower_walls(walls);
            let decor = std::mem::take(&mut self.areas[k].decor);
            self.remove_area_object(decor);
            let new: Vec<TilePos> = old.iter().map(|t| (t.0 + dir.0 * n, t.1 + dir.1 * n)).filter(|t| self.loaded.map.in_bounds(t.0, t.1)).collect();
            // (Swept: who stands on the way, from the old line, the gaps where creatures stood when it rose too, to the
            // new one, ends up beyond the wall.)
            let line: Vec<TilePos> = match (old.iter().map(|t| t.0).min(), old.iter().map(|t| t.0).max(), old.iter().map(|t| t.1).min(), old.iter().map(|t| t.1).max()) {
                (Some(x0), Some(x1), Some(y0), Some(y1)) if x0 == x1 => (y0..=y1).map(|y| (x0, y)).collect(),
                (Some(x0), Some(x1), Some(y0), Some(y1)) if y0 == y1 => (x0..=x1).map(|x| (x, y0)).collect(),
                _ => old.clone(),
            };
            let mut swept: Vec<Who> = Vec::new();
            for t in &line {
                for s in 0..=n {
                    if let Some(w) = self.who_at((t.0 + dir.0 * s, t.1 + dir.1 * s)) {
                        if w != caster && !swept.contains(&w) {
                            swept.push(w);
                        }
                    }
                }
            }
            for w in &swept {
                let p = self.who_tile(*w);
                // (Along the wall's way, to the tile past its new place.)
                let along = (p.0 - old[0].0) * dir.0 + (p.1 - old[0].1) * dir.1;
                // (Swept over a chasm's edge: the save against the caster's spell DC.)
                let dc = self.spell_dc(caster);
                self.force_move(*w, (p.0 - dir.0, p.1 - dir.1), (n - along + 1).max(1), false, super::chasms::Edge::Dc(dc));
            }
            let effect = self.areas[k].effect.clone();
            let walls = self.raise_walls(&new, &effect);
            let decor = self.place_area_object(&effect.prop, &new);
            let a = &mut self.areas[k];
            a.tiles = new;
            a.walls = walls;
            a.decor = decor;
            a.center = (a.center.0 + dir.0 * n, a.center.1 + dir.1 * n);
            let name = self.project.db.spell(&self.areas[k].spell).map_or(String::new(), |d| crate::lang::tr(&d.name));
            self.fight_log(format!("{name}: {} {}", crate::lang::tr_ui("moves"), crate::lang::feet((n * 5) as f32)));
            for w in swept {
                if k < self.areas.len() {
                    self.areas[k].hit.retain(|x| *x != w);
                    self.area_acts(k, w);
                }
            }
        }
    }

    /// Tiles within `r` of `c` (the grid's distance).
    pub(in crate::runtime) fn circle_tiles(&self, c: TilePos, r: i32) -> Vec<TilePos> {
        let mut out = Vec::new();
        for dy in -r..=r {
            for dx in -r..=r {
                out.push((c.0 + dx, c.1 + dy));
            }
        }
        out
    }

    /// The line of a wall `len` tiles long across `at`, square to the line from the caster (whoever stands there:
    /// those a wall's parts act on when it appears).
    pub(in crate::runtime) fn wall_line(&self, caster: Who, at: TilePos, len: i32) -> Vec<TilePos> {
        let from = self.who_tile(caster);
        let (dx, dy) = (at.0 - from.0, at.1 - from.1);
        // (Across the way to the caster: a horizontal wall when it looks up or down.)
        let along = if dy.abs() >= dx.abs() { (1, 0) } else { (0, 1) };
        (-(len / 2)..len - len / 2).map(|k| (at.0 + along.0 * k, at.1 + along.1 * k)).collect()
    }

    /// A wall `len` tiles long across `at`, square to the line from the caster (free tiles only).
    fn wall_tiles(&self, caster: Who, at: TilePos, len: i32) -> Vec<TilePos> {
        self.wall_line(caster, at, len)
            .into_iter()
            .filter(|t| self.who_at(*t).is_none() && feet_tile(self.player().pos, self.ts()) != *t && !self.tile_solid(t.0, t.1))
            .collect()
    }

    /// The tiles an area covers now (a following one: around its caster).
    fn area_now(&self, k: usize) -> Vec<TilePos> {
        let a = &self.areas[k];
        if a.effect.follows {
            self.circle_tiles(self.who_tile(a.caster), a.radius.max(1))
        } else {
            a.tiles.clone()
        }
    }

    /// The areas covering tile `t` on this map.
    fn areas_at(&self, t: TilePos) -> Vec<usize> {
        (0..self.areas.len()).filter(|&k| self.areas[k].map == self.loaded.map.name && self.area_now(k).contains(&t)).collect()
    }

    /// Whether `who` is one the area hinders (all, or the caster's foes with `foes_only`; the
    /// caster's own following area spares it).
    fn area_touches(&self, k: usize, who: Who) -> bool {
        let a = &self.areas[k];
        if who == a.caster && (a.effect.follows || a.effect.foes_only) {
            return false;
        }
        if !a.effect.foes_only {
            return true;
        }
        let side = |w: Who| match &self.fight {
            Some(c) => c.fighter(w).map(|f| f.side),
            None => Some(if self.in_party(w) { Side::Party } else { Side::Enemy }),
        };
        side(who) != side(a.caster)
    }

    /// Lasting areas that hide tile `t`: `Some("darkness")` (darkvision doesn't help),
    /// `Some("fog")`.
    pub(super) fn area_obscures(&self, t: TilePos) -> Option<&'static str> {
        let ks = self.areas_at(t);
        if ks.iter().any(|k| self.areas[*k].effect.dark) {
            Some("darkness")
        } else if ks.iter().any(|k| self.areas[*k].effect.obscures) {
            Some("fog")
        } else {
            None
        }
    }

    /// Whether a lasting area makes tile `t` difficult for `who`.
    pub(super) fn area_difficult(&self, t: TilePos, who: Who) -> bool {
        self.areas_at(t).into_iter().any(|k| self.areas[k].effect.difficult && self.area_touches(k, who))
    }

    /// Whether `who` stands in a Silence.
    pub(super) fn silenced(&self, who: Who) -> bool {
        let t = self.who_tile(who);
        self.areas_at(t).into_iter().any(|k| self.areas[k].effect.silence)
    }

    /// Whether `who` stands in an Antimagic Field (no spell is cast there).
    pub(super) fn in_antimagic(&self, who: Who) -> bool {
        let t = self.who_tile(who);
        self.areas_at(t).into_iter().any(|k| self.areas[k].effect.no_magic)
    }

    /// The spell whose barrier keeps a spell of level `level` cast by `caster` from having an effect on `target`
    /// (Globe of Invulnerability: up to its level, Antimagic Field: every one): an area around `target` with a
    /// ward that `caster` stands outside of. None = it acts.
    pub(super) fn warded_from(&self, caster: Who, target: Who, level: u32) -> Option<String> {
        if caster == target {
            return None;
        }
        let (t, c) = (self.who_tile(target), self.who_tile(caster));
        self.areas_at(t).into_iter().find_map(|k| {
            let a = &self.areas[k];
            let own = self.project.db.spell(&a.spell).map_or(0, |d| d.level);
            let ward = a.effect.ward + a.slot.saturating_sub(own);
            let blocks = a.effect.no_magic || (a.effect.ward > 0 && level <= ward);
            (blocks && !self.area_now(k).contains(&c)).then(|| a.spell.clone())
        })
    }

    /// Whether a lasting area keeps `who` from stepping onto tile `t` in a fight (Antilife Shell): one with *keep
    /// out* that hinders it, of a creature type its spell works on.
    pub(super) fn area_keeps_out(&self, t: TilePos, who: Who) -> bool {
        self.areas_at(t).into_iter().any(|k| {
            let a = &self.areas[k];
            // (The creature types of the mode it was cast in: Magic Circle's.)
            let typed = a.only.as_ref().is_none_or(|(types, not)| crate::skills::type_matches(&self.who_kind(who), types) != *not);
            a.effect.keep_out && self.area_touches(k, who) && typed
        })
    }

    /// The area's parts act again on `who` (a turn's start, entering, a step).
    fn area_acts(&mut self, k: usize, who: Who) {
        let (spell, slot, caster) = (self.areas[k].spell.clone(), self.areas[k].slot, self.areas[k].caster);
        let Some(d) = self.project.db.spell(&spell).cloned() else { return };
        self.areas[k].hit.push(who);
        self.spell_on(caster, &d, slot, &[who], None, true);
    }

    /// `who` starts its turn (in a fight) or six seconds pass (outside one): the repeating areas it
    /// is in act on it.
    pub(super) fn areas_turn(&mut self, who: Who) {
        let t = self.who_tile(who);
        for k in self.areas_at(t) {
            if k < self.areas.len() && self.areas[k].effect.repeat && self.area_touches(k, who) {
                self.areas[k].hit.retain(|w| *w != who);
                self.area_acts(k, who);
            }
        }
    }

    /// `who` stepped onto `t`: the repeating areas there act (once a turn; every tile with
    /// `per_tile`).
    pub(super) fn areas_step(&mut self, who: Who, t: TilePos) {
        for k in self.areas_at(t) {
            if k >= self.areas.len() {
                continue;
            }
            let a = &self.areas[k];
            if !a.effect.repeat || !self.area_touches(k, who) || (!a.effect.per_tile && a.hit.contains(&who)) {
                continue;
            }
            self.area_acts(k, who);
        }
    }

    /// The `hit` lists start over with `who`'s turn.
    pub(super) fn areas_new_turn(&mut self, who: Who) {
        for a in &mut self.areas {
            a.hit.retain(|w| *w != who);
        }
    }

    /// Time passes: `dt` seconds outside fights (every six seconds everyone inside a repeating area
    /// is hit), in a fight a round on the caster's turn (`only`). Areas of another map are gone.
    pub(super) fn tick_areas(&mut self, dt: f32, only: Option<Who>) {
        let map = self.loaded.map.name.clone();
        self.areas.retain(|a| a.map == map);
        let mut k = 0;
        while k < self.areas.len() {
            if only.is_none_or(|w| w == self.areas[k].caster) {
                self.areas[k].left -= dt;
                if self.areas[k].left <= 0.0 {
                    self.end_area(k);
                    continue;
                }
            }
            k += 1;
        }
        if only.is_some() || self.fight.is_some() {
            return;
        }
        let (mut due, mut movers) = (Vec::new(), Vec::new());
        for (k, a) in self.areas.iter_mut().enumerate() {
            a.tick -= dt;
            if a.tick <= 0.0 {
                a.tick += crate::srd::conditions::ROUND;
                if a.effect.repeat || a.effect.turn_end {
                    due.push(k);
                }
                // (A moving wall moves every six seconds while exploring, as on its caster's turns in a fight.)
                if a.effect.moves > 0 && !movers.contains(&a.caster) {
                    movers.push(a.caster);
                }
            }
        }
        for w in movers {
            self.areas_move(w);
        }
        for k in due {
            let mut inside: Vec<Who> = vec![Who::HERO];
            inside.extend(self.loaded.entities.iter().filter(|e| e.active && e.kind == crate::entity::EntityKind::Character && e.max_hp > 0 && self.hp_of(e) > 0).map(|e| e.who()));
            let tiles = self.area_now(k);
            for w in inside {
                if k < self.areas.len() && tiles.contains(&self.who_tile(w)) && self.area_touches(k, w) {
                    self.area_acts(k, w);
                }
            }
        }
    }

    /// Area `k` ends (a wall's tiles are as they were).
    fn end_area(&mut self, k: usize) {
        let a = self.areas.remove(k);
        self.lower_walls(a.walls);
        self.remove_area_object(a.decor);
    }

    /// The spell sources of the lasting areas covering tile `p` (Dispel Magic).
    pub(super) fn area_sources_at(&self, p: TilePos) -> Vec<String> {
        self.areas_at(p).into_iter().map(|k| self.areas[k].source.clone()).collect()
    }

    /// The areas of a spell's source end with it (concentration).
    pub(super) fn end_areas_of(&mut self, source: &str) {
        while let Some(k) = self.areas.iter().position(|a| a.source == source) {
            self.end_area(k);
        }
    }

    /// The map is left: its lasting areas end, what they made of its tiles and decorations is as before.
    pub(super) fn end_areas_here(&mut self) {
        while let Some(k) = self.areas.iter().position(|a| a.map == self.loaded.map.name) {
            self.end_area(k);
        }
        self.areas.clear();
    }

    /// Draws the areas on the map (world space): fog grey, darkness black, walls stone, the
    /// others a tint by what they do.
    pub(super) fn draw_areas(&self) {
        let ts = self.ts();
        for k in 0..self.areas.len() {
            let a = &self.areas[k];
            if a.map != self.loaded.map.name {
                continue;
            }
            let e = &a.effect;
            // (A spell-made object shows as its prop's model, its tiles only faintly tinted.)
            if !a.decor.is_empty() {
                for t in self.area_now(k) {
                    let r = self.on_deck(Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts));
                    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.75, 0.62, 1.0, 0.12));
                }
                continue;
            }
            let col = if e.dark {
                Color::new(0.0, 0.0, 0.02, 0.85)
            } else if e.wall && !e.passable {
                Color::new(0.45, 0.43, 0.4, 0.95)
            } else if e.obscures {
                Color::new(0.78, 0.8, 0.82, 0.6)
            } else if e.no_magic || e.ward > 0 || e.keep_out {
                Color::new(0.75, 0.62, 1.0, 0.16)
            } else if e.silence {
                Color::new(0.4, 0.5, 0.9, 0.18)
            } else if e.foes_only {
                Color::new(1.0, 0.85, 0.4, 0.18)
            } else if e.difficult && !e.repeat {
                Color::new(0.45, 0.3, 0.15, 0.25)
            } else {
                Color::new(1.0, 0.5, 0.3, 0.2)
            };
            for t in self.area_now(k) {
                // (On a pier or a bridge: on its top.)
                let r = self.on_deck(Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts));
                draw_rectangle(r.x, r.y, r.w, r.h, col);
            }
        }
    }

    /// `areas=` for `status`: `spell:tiles:seconds` per area (`-` without).
    pub(super) fn areas_status(&self) -> String {
        if self.areas.is_empty() {
            return "-".into();
        }
        // (A spell-made object: `+N` decorations of its prop, `@x,y` the aimed tile.)
        (0..self.areas.len())
            .map(|k| {
                let a = &self.areas[k];
                let object = if a.decor.is_empty() { String::new() } else { format!("+{}{}", a.decor.len(), if a.effect.cage { "cage" } else { "" }) };
                format!("{}:{}:{:.0}s{object}@{},{}", a.spell, self.area_now(k).len(), a.left, a.center.0, a.center.1)
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use crate::skills::{Lasting, SpellDef, SpellPart};

    #[test]
    fn the_library_spells_keep_their_areas() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/spells.ron");
        let spells: Vec<SpellDef> = ron::from_str(&std::fs::read_to_string(lib).unwrap()).unwrap();
        let lasting = |id: &str| spells.iter().find(|s| s.id == id).and_then(|s| s.parts.iter().find_map(|p| if let SpellPart::Lasting { effect } = p { Some(effect.clone()) } else { None }));
        let sg = lasting("spirit-guardians").unwrap();
        assert!(sg.follows && sg.foes_only && sg.repeat && sg.later && sg.feet == 15);
        assert!(lasting("darkness").unwrap().dark && lasting("wall-of-stone").unwrap().wall);
        let spike = lasting("spike-growth").unwrap();
        assert!(spike.per_tile && spike.difficult);
        // (Only the switches set are written.)
        let text = ron::to_string(&Lasting { obscures: true, ..Default::default() }).unwrap();
        assert_eq!(text, "(obscures:true)");
    }

    #[test]
    fn revival_spells_need_their_diamonds() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/spells.ron");
        let spells: Vec<SpellDef> = ron::from_str(&std::fs::read_to_string(lib).unwrap()).unwrap();
        let get = |id: &str| spells.iter().find(|s| s.id == id).unwrap();
        let r = get("revivify");
        assert_eq!(r.costly, Some(crate::skills::Costly { item: "diamond".into(), count: 3 }));
        assert!(matches!(r.parts[..], [SpellPart::Revive { full: false, .. }]));
        assert!(matches!(get("resurrection").parts[..], [SpellPart::Revive { full: true, .. }]));
        // (A spell without one writes nothing.)
        assert!(get("fireball").costly.is_none());
    }
}
