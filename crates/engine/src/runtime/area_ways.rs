//! Lasting areas that break or go their own way (`areas.rs`): a wall whose ten-foot sections attacks destroy (Wall of Ice, frigid air
//! left in their place) and a creature's own area that stays while it concentrates (a djinni's whirlwind), moves at the start of its
//! turns and carries those it holds.

use super::areas::LiveArea;
use super::turns::casting::CastAt;
use super::who::Who;
use super::Game;
use crate::path::TilePos;
use crate::skills::{Enters, Lasting};
use crate::srd::conditions;
use crate::srd::StatAction;

/// How many tiles one section of a wall is (ten feet).
const SECTION: usize = 2;

impl Game {
    /// The wall that attacks can break on tile `t`: its area and the section.
    pub(super) fn breakable_at(&self, t: TilePos) -> Option<(usize, usize)> {
        (0..self.areas.len()).filter(|k| self.areas[*k].map == self.loaded.map.name).find_map(|k| self.areas[k].sections.iter().position(|s| s.1 > 0 && s.0.contains(&t)).map(|s| (k, s)))
    }

    /// The sections of a wall on `tiles` with `effect`, each with its hit points (none when nothing breaks it).
    pub(super) fn wall_sections(tiles: &[TilePos], effect: &Lasting) -> Vec<(Vec<TilePos>, i32)> {
        if !effect.wall || effect.section_hp == 0 {
            return Vec::new();
        }
        tiles.chunks(SECTION).map(|c| (c.to_vec(), effect.section_hp as i32)).collect()
    }

    /// The current fighter attacks the wall on tile `t` with the first of its attacks that reaches it (SRD 5.2.1, Wall of Ice: "an object
    /// that can be damaged and thus breached").
    pub(super) fn strike_wall(&mut self, t: TilePos) -> Result<(), &'static str> {
        let who = self.fight.as_ref().ok_or("No fight")?.current().who;
        let (k, s) = self.breakable_at(t).ok_or("No one there")?;
        self.act_ready(super::turns::TurnAct::Attack)?;
        let dist = self.dist_to(who, t);
        let (from, ts) = (self.who_tile(who), self.ts());
        let mid = |p: TilePos| gfx::prelude::vec2((p.0 as f32 + 0.5) * ts, (p.1 as f32 + 0.5) * ts);
        let clear = crate::grid::line_tiles(mid(from), mid(t), ts).filter(|p| *p != t && *p != from).all(|p| !self.blocks_shot(p.0, p.1));
        let specs = self.attack_specs(who);
        let reaches = |x: &&super::turns::AttackSpec| !x.thrown && !x.net && self.attack_fits(who, x) && if x.ranged { clear && dist <= x.long.max(x.range) } else { dist <= x.reach.max(1) };
        let spec = specs.iter().filter(reaches).min_by_key(|x| x.ranged == (dist <= 1)).cloned().ok_or("Out of reach")?;
        if !self.pay_ammo(who, &spec) {
            return Err("Out of ammunition");
        }
        let effect = self.areas[k].effect.clone();
        let roll = crate::srd::combat::attack(spec.bonus, effect.section_ac, crate::srd::Mode::Normal, spec.crit_on, false);
        let mut dealt = 0;
        if roll.hit {
            let dice = |d: &str| if roll.crit { crate::srd::combat::crit_dice(d) } else { d.to_string() };
            let mut parts = vec![(super::turns::roll_damage(&dice(&spec.dice), spec.reroll_low), spec.damage_type)];
            parts.extend(spec.extra.iter().filter(|x| x.moved_ft == 0).map(|x| (super::turns::roll_damage(&dice(&x.dice), false), x.damage_type)));
            dealt = parts.iter().map(|(n, t)| if t.is_some_and(|t| effect.section_immune.contains(&t)) { 0 } else if t.is_some_and(|t| effect.section_weak.contains(&t)) { n * 2 } else { *n }).sum();
        }
        let name = self.project.db.spell(&self.areas[k].spell).map_or(String::new(), |d| crate::lang::tr(&d.name));
        let result = if roll.hit { format!("{}, {dealt}", crate::lang::tr_ui("hit")) } else { crate::lang::tr_ui("miss").into_owned() };
        let with = if spec.name.is_empty() { String::new() } else { format!(" ({})", crate::lang::tr(&spec.name)) };
        let line = format!("{} > {name}{with}: {}: {result}", self.who_name(who), roll.text());
        self.fight_log(line);
        self.start_fight_strike(who);
        self.audio.play(&self.project.config.sfx.attack);
        self.attack_spent(who, &spec);
        self.areas[k].sections[s].1 -= dealt;
        if self.areas[k].sections[s].1 <= 0 {
            self.breach(k, s);
        }
        Ok(())
    }

    /// Section `s` of the wall of area `k` is destroyed: its tiles are open again, and what the spell leaves there (the parts after
    /// `SpellPart::Breached`) acts on whoever moves through, as long as the spell lasts.
    fn breach(&mut self, k: usize, s: usize) {
        let gone = self.areas[k].sections.remove(s).0;
        let w = self.loaded.map.width as i32;
        let here = |i: usize| gone.contains(&((i as i32) % w, (i as i32) / w));
        let (down, stands): (Vec<_>, Vec<_>) = std::mem::take(&mut self.areas[k].walls).into_iter().partition(|x| here(x.0));
        self.areas[k].walls = stands;
        self.lower_walls(down);
        self.areas[k].tiles.retain(|t| !gone.contains(t));
        let decor = std::mem::take(&mut self.areas[k].decor);
        if !decor.is_empty() {
            self.remove_area_object(decor);
            let (prop, tiles) = (self.areas[k].effect.prop.clone(), self.areas[k].tiles.clone());
            self.areas[k].decor = self.place_area_object(&prop, &tiles);
        }
        let a = &self.areas[k];
        let spell = self.project.db.spell(&a.spell);
        let name = spell.map_or(String::new(), |d| crate::lang::tr(&d.name));
        let leaves = spell.is_some_and(|d| !d.clone().breached().parts.is_empty());
        let air = LiveArea {
            effect: Lasting { repeat: true, later: true, enters: Enters::OwnMove, ..Default::default() },
            center: gone[0],
            tiles: gone,
            breached: true,
            hit: Vec::new(),
            walls: Vec::new(),
            decor: Vec::new(),
            sections: Vec::new(),
            radius: 0,
            only: None,
            action: None,
            dealt: 0,
            spell: a.spell.clone(),
            slot: a.slot,
            source: a.source.clone(),
            caster: a.caster,
            left: a.left,
            map: a.map.clone(),
            tick: a.tick,
            dir: a.dir,
        };
        if leaves {
            self.areas.push(air);
        }
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("a section is destroyed")));
    }

    /// `who`'s action `a` leaves its area behind, at `at`, for as long as it concentrates (a djinni's whirlwind), or takes it along
    /// (a darkmantle's darkness, `StatAction::darkness`).
    pub(super) fn start_action_area(&mut self, who: Who, a: &StatAction, at: TilePos) {
        let d = self.action_spell(a);
        let source = self.spell_source(who, &d);
        if self.concentration_of(who).as_deref() != Some(source.as_str()) {
            return;
        }
        let tiles = self.area_tiles(who, &d, at);
        let feet = a.area.map_or(0, |x| x.feet);
        let effect = if a.darkness { Lasting { dark: true, follows: true, feet, ..Default::default() } } else { Lasting { repeat: true, ..Default::default() } };
        let hit = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().map(|f| f.who).filter(|w| self.who_space(*w).iter().any(|t| tiles.contains(t))).collect());
        let left = d.duration_rounds.max(1) as f32 * conditions::ROUND;
        self.areas.push(LiveArea { spell: d.id.clone(), slot: 0, source, caster: who, effect, tiles, radius: if a.darkness { (feet / 5) as i32 } else { 0 }, left, map: self.loaded.map.name.clone(), hit, walls: Vec::new(), tick: conditions::ROUND, center: at, decor: Vec::new(), only: None, dir: (0, 0), dealt: 0, sections: Vec::new(), breached: false, action: Some(Box::new(a.clone())) });
    }

    /// `who`'s own areas act on somebody: its action's save, damage (rolled once for all of them) and condition, against the action's DC.
    pub(super) fn action_area_acts(&mut self, caster: Who, a: &StatAction, whom: &[Who]) {
        let d = self.action_spell(a);
        let held = std::mem::take(&mut self.resolving);
        (self.resolving.action_dc, self.resolving.action) = (Some(a.dc), Some(a.clone()));
        self.spell_on(caster, &d, 0, whom, None, true);
        self.resolving = held;
    }

    /// The start of `who`'s turn: its whirlwind moves toward the nearest foe outside it, as far as it goes (`StatAction::whirl_ft`), takes
    /// those it holds along and acts on whom it comes over (SRD 5.2.1, *Djinni*).
    pub(super) fn whirl_moves(&mut self, who: Who) {
        for k in 0..self.areas.len() {
            let Some((a, center, old)) = self.areas.get(k).filter(|x| x.caster == who && x.map == self.loaded.map.name).and_then(|x| x.action.clone().map(|a| (a, x.center, x.tiles.clone()))) else { continue };
            let Some(side) = self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| f.side) else { continue };
            let up = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| !f.down && !f.out);
            let next = self.fight.as_ref().and_then(|c| c.order.iter().filter(|f| f.side != side && up(f.who)).map(|f| self.who_tile(f.who)).filter(|t| !old.contains(t)).min_by_key(|t| ((t.0 - center.0).abs().max((t.1 - center.1).abs()), *t)));
            let (Some(to), n) = (next, (a.whirl_ft / 5) as i32) else { continue };
            let by = ((to.0 - center.0).clamp(-n, n), (to.1 - center.1).clamp(-n, n));
            if by == (0, 0) {
                continue;
            }
            let on = |t: &TilePos| (t.0 + by.0, t.1 + by.1);
            let tiles: Vec<TilePos> = old.iter().map(on).filter(|t| self.loaded.map.in_bounds(t.0, t.1)).collect();
            // (None of its own side in its way.)
            let own = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.side == side && f.who != who && !f.out && self.who_space(f.who).iter().any(|t| tiles.contains(t))));
            if own {
                continue;
            }
            let source = self.areas[k].source.clone();
            let name = crate::lang::tr(&a.name);
            self.fight_log(format!("{name}: {} {}", crate::lang::tr_ui("moves"), crate::lang::feet((by.0.abs().max(by.1.abs()) * 5) as f32)));
            let mut held: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| !f.out).map(|f| f.who).filter(|w| self.who_conditions(*w).iter().any(|x| x.source == source)).collect());
            // (Those in front first, out of the way of the others.)
            held.sort_by_key(|w| {
                let t = self.who_tile(*w);
                -(t.0 * by.0 + t.1 * by.1)
            });
            for w in &held {
                let (t, n) = (on(&self.who_tile(*w)), self.space_n(*w));
                let taken: Vec<TilePos> = self.fighter_tiles(*w).into_iter().map(|x| x.2).collect();
                if self.space_for(t, n, true).is_some_and(|s| !s.1 && !s.0.iter().any(|p| taken.contains(p))) && self.chasm_in_space(t, n).is_none() {
                    self.put_space(*w, t, n);
                }
            }
            let come = self.area_goes(k, tiles, on(&center));
            for w in come.into_iter().filter(|w| !held.contains(w)) {
                self.action_area_acts(who, &a, &[w]);
            }
        }
        self.whirl_lets_go();
    }

    /// Whoever is out of the whirlwind that held it is free ("While in the whirlwind").
    pub(super) fn whirl_lets_go(&mut self) {
        let list: Vec<(String, Vec<TilePos>)> = self.areas.iter().filter(|a| a.action.is_some()).map(|a| (a.source.clone(), a.tiles.clone())).collect();
        for (source, tiles) in list {
            let out: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().map(|f| f.who).filter(|w| self.who_conditions(*w).iter().any(|a| a.source == source) && !self.who_space(*w).iter().any(|t| tiles.contains(t))).collect());
            for w in out {
                if let Some(l) = self.who_conditions_mut(w) {
                    conditions::remove_source(l, &source);
                }
            }
        }
    }

    /// The fight is over: what a creature's action kept there (a whirlwind) is gone.
    pub(super) fn end_action_areas(&mut self) {
        while let Some(k) = self.areas.iter().position(|a| a.action.is_some()) {
            let source = self.areas[k].source.clone();
            self.end_areas_of(&source);
        }
    }

    /// The bulette's Deadly Leap: `who` comes down beside `target`, on the nearest free space it fits in (`StatAction::leaps`).
    pub(super) fn leaps_beside(&mut self, who: Who, at: CastAt) {
        let to = match at {
            CastAt::On(w) => self.who_tile(w),
            CastAt::Tile(t) => t,
        };
        let n = self.space_n(who);
        let taken: Vec<TilePos> = self.fighter_tiles(who).into_iter().map(|x| x.2).collect();
        let fits = |t: TilePos| self.space_for(t, n, false).is_some_and(|s| !s.1 && !s.0.iter().any(|p| taken.contains(p))) && self.chasm_in_space(t, n).is_none();
        let here = self.who_tile(who);
        let spot = self.circle_tiles(to, n + 1).into_iter().filter(|t| *t == here || fits(*t)).min_by_key(|t| ((t.0 - to.0).pow(2) + (t.1 - to.1).pow(2), *t));
        let Some(t) = spot.filter(|t| *t != here) else { return };
        let was = self.who_space(who);
        self.put_space(who, t, n);
        let now = self.who_space(who);
        self.areas_on_way(who, &[was, now], true);
    }
}
