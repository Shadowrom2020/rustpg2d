//! What happens around a creature by itself (`StatBlock::auras`, SRD 5.2.1): a burst when it dies (a magmin, a balor), an aura or a
//! stench that acts at the end of the creature's own turn (a salamander's heat), at the start or the end of another's turn near it
//! (a ghast's Stench, a chain devil's gaze) or when the two come near each other, ground that is hard to cross (a gibbering
//! mouther's) and allies given heart (a hobgoblin captain's). What one does is a save action (`StatAction`) of its own, made as any
//! other ([`Game::action_area_acts`]). Auras count in fights, where turns are; one on the party's or the foes' side acts by its text
//! on whoever it names. Bystanders are no part of a fight, so nothing here touches them; a burst outside a fight spares them too.

use std::collections::HashSet;

use gfx::prelude::*;

use super::{Game, Show, Side, Who};
use crate::entity::EntityKind;
use crate::grid::TilePos;
use crate::srd::conditions::{self, LastsUntil};
use crate::srd::{AuraWhen, StatAction, StatAura};

/// What standing in an aura is worth to the AI in feet of walking: one of its own side's (it goes round it, but doesn't give up a
/// blow for it) and a foe's.
const KEEPS_OFF: (i32, i32) = (30, 15);

impl Game {
    /// The auras and bursts of `who`: its stat block's (of the shape it is in).
    fn auras_of(&self, who: Who) -> Vec<StatAura> {
        let form = if who.is_hero() { self.hero_form_block() } else { self.member_form_block(who) };
        match form {
            Some(b) => b.auras,
            None => self.who_index(who).and_then(|i| self.stat_block(&self.loaded.entities[i])).map_or(Vec::new(), |b| b.auras.clone()),
        }
    }

    /// Whether `who`'s aura `a` is there now: the creature stands, can act when the text asks for it, is in water when it asks for that.
    fn aura_holds(&self, who: Who, a: &StatAura) -> bool {
        let up = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| !f.out && !f.down && (!a.reaction || self.may_react(f)));
        up && !self.apart(who) && (!(a.while_able || a.reaction) || conditions::can_act(self.who_conditions(who))) && (!a.does.in_water || self.in_water(who))
    }

    /// The auras in the fight that are there now and `wanted`, with whose they are.
    fn live_auras(&self, wanted: impl Fn(&StatAura) -> bool) -> Vec<(Who, StatAura)> {
        let Some(c) = &self.fight else { return Vec::new() };
        let all = c.order.iter().filter(|f| !f.out).flat_map(|f| self.auras_of(f.who).into_iter().map(move |a| (f.who, a)));
        all.filter(|(w, a)| wanted(a) && self.aura_holds(*w, a)).collect()
    }

    /// The tiles `a` around `who` covers: its emanation, no further than walls let it (SRD 5.2.1, *Emanation*).
    fn aura_tiles(&self, who: Who, a: &StatAction) -> Vec<TilePos> {
        let d = self.action_spell(&StatAction { around: true, spell: String::new(), ..a.clone() });
        if d.area.is_none() {
            return Vec::new();
        }
        self.area_tiles(who, &d, self.who_tile(who)).into_iter().filter(|t| self.loaded.map.in_bounds(t.0, t.1) && self.clear_way(who, *t)).collect()
    }

    fn stands_on(&self, who: Who, tiles: &[TilePos]) -> bool {
        self.who_space(who).iter().any(|t| tiles.contains(t))
    }

    /// Whether `a` of `owner`'s does anything to `w`: another one, whom the text names, not one a mere condition can't touch.
    fn aura_takes(&self, owner: Who, a: &StatAura, w: Who) -> bool {
        let does = &a.does;
        if w == owner || self.apart(w) || !self.action_takes(owner, does, w) || (a.reaction && !self.can_see(owner, w)) {
            return false;
        }
        let hurts = !does.dice.is_empty() || !does.spell.is_empty();
        let down = self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| f.down);
        hurts || (!down && (does.condition.is_none_or(|c| !self.immune_to_condition(w, c)) || !does.after.buffs.is_empty()))
    }

    /// `owner`'s aura acts on `whom` (those of them it takes): its save, damage and condition.
    fn aura_acts(&mut self, owner: Who, a: &StatAura, whom: &[Who]) {
        let whom: Vec<Who> = whom.iter().copied().filter(|w| self.aura_takes(owner, a, *w)).collect();
        if whom.is_empty() {
            return;
        }
        let name = self.who_name(owner);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(owner).filter(|_| a.reaction) {
                f.reacted = true;
            }
            c.aura_hit.extend(whom.iter().map(|w| (owner, a.does.name.clone(), *w)));
            c.log(format!("{name}: {}", crate::lang::tr(&a.does.name)));
        }
        self.action_area_acts(owner, &a.does, &whom);
        // (Taken on its own turn, "until the end of its turn" is this one: a chain devil's gaze.)
        let current = self.fight.as_ref().map(|c| c.current().who);
        if a.does.until == LastsUntil::TargetEnd && a.does.rounds <= 1 {
            let source = format!("{}{}@{}", conditions::ACTION, a.does.name, self.who_tag(owner));
            for w in whom.into_iter().filter(|w| Some(*w) == current) {
                for x in self.who_conditions_mut(w).into_iter().flatten().filter(|x| x.source == source) {
                    x.remaining = x.remaining.map(|r| r.min(conditions::ROUND * 0.5));
                }
            }
        }
    }

    /// Whether `a` of `owner`'s has acted on `w` this turn already.
    fn aura_had(&self, owner: Who, a: &StatAura, w: Who) -> bool {
        self.fight.as_ref().is_some_and(|c| c.aura_hit.iter().any(|(o, n, x)| *o == owner && *n == a.does.name && *x == w))
    }

    /// Whether `who` is still in the fight, dying or not.
    fn in_fight(&self, who: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| !f.out)
    }

    /// The auras that act at moment `when` of `who`'s turn, on it.
    fn auras_on_turn(&mut self, who: Who, when: AuraWhen) {
        for (owner, a) in self.live_auras(|a| a.when.contains(&when)) {
            if !self.in_fight(who) {
                return;
            }
            // (One before may have changed it: its reaction spent, its creature dead.)
            if owner != who && self.aura_holds(owner, &a) && !self.aura_had(owner, &a, who) && self.stands_on(who, &self.aura_tiles(owner, &a.does)) {
                self.aura_acts(owner, &a, &[who]);
            }
        }
    }

    /// `who`'s turn starts: what acts on whoever starts its turn there (a ghast's Stench).
    pub(super) fn auras_turn_start(&mut self, who: Who) {
        self.auras_on_turn(who, AuraWhen::TurnStart);
    }

    /// `who`'s turn ends: what acts on whoever ends its turn there, and `who`'s own auras on everyone in them (a fire elemental's).
    pub(super) fn auras_turn_end(&mut self, who: Who) {
        self.auras_on_turn(who, AuraWhen::TurnEnd);
        for a in self.auras_of(who).into_iter().filter(|a| a.when.contains(&AuraWhen::OwnTurnEnd)) {
            if !self.aura_holds(who, &a) {
                continue;
            }
            let tiles = self.aura_tiles(who, &a.does);
            let inside = self.fighters_on(&tiles);
            self.aura_acts(who, &a, &inside);
            self.aura_ignites(&a, &tiles);
        }
    }

    /// Everyone still in the fight whose space touches `tiles`.
    fn fighters_on(&self, tiles: &[TilePos]) -> Vec<Who> {
        self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| !f.out && self.stands_on(f.who, tiles)).map(|f| f.who).collect())
    }

    /// `who` came from the first of the spaces `way` through the others to where it is now: the auras it came into act on it, and its own
    /// on whom they came over, once a turn (`AuraWhen::Enters`).
    pub(in crate::runtime) fn auras_on_way(&mut self, who: Who, way: &[Vec<TilePos>]) {
        for (owner, a) in self.live_auras(|a| a.when.contains(&AuraWhen::Enters)) {
            if !self.in_fight(who) {
                return;
            }
            if !self.aura_holds(owner, &a) {
                continue;
            }
            let tiles = self.aura_tiles(owner, &a.does);
            let touches = |s: &[TilePos]| s.iter().any(|t| tiles.contains(t));
            let come: Vec<Who> = if owner == who {
                // (Where it was before: moved by as much.)
                let (Some(was), Some(is)) = (way.first().and_then(|s| s.first()), self.who_space(who).first().copied()) else { continue };
                let by = (is.0 - was.0, is.1 - was.1);
                self.fighters_on(&tiles).into_iter().filter(|w| !self.who_space(*w).iter().any(|t| tiles.contains(&(t.0 + by.0, t.1 + by.1)))).collect()
            } else if way.windows(2).any(|s| !touches(&s[0]) && touches(&s[1])) {
                vec![who]
            } else {
                continue;
            };
            let come: Vec<Who> = come.into_iter().filter(|w| !self.aura_had(owner, &a, *w)).collect();
            self.aura_acts(owner, &a, &come);
        }
    }

    /// `who` has just died: what bursts from it (`AuraWhen::Dies`), on everyone around it, in a fight and outside one. Its body is
    /// still where it fell. Outside a fight no friendly one and no bystander is harmed, as in one.
    pub(in crate::runtime) fn bursts(&mut self, who: Who) {
        for a in self.auras_of(who).into_iter().filter(|a| a.when.contains(&AuraWhen::Dies)) {
            let tiles = self.aura_tiles(who, &a.does);
            let near = if self.fight.is_some() {
                self.fighters_on(&tiles)
            } else {
                let there = |e: &crate::runtime::RtEntity| e.active && e.kind == EntityKind::Character && e.max_hp > 0 && self.hp_of(e) > 0 && (e.hostile || e.companion.is_some());
                let others = self.loaded.entities.iter().filter(|e| there(e)).map(|e| e.who());
                std::iter::once(Who::HERO).filter(|_| self.hp() > 0).chain(others).filter(|w| self.stands_on(*w, &tiles)).collect()
            };
            self.show(Show::Covered(tiles.clone()));
            if self.fight.is_none() {
                self.ui.toast(format!("{}: {}", self.who_name(who), crate::lang::tr(&a.does.name)));
            } else if near.iter().all(|w| !self.aura_takes(who, &a, *w)) {
                // (Nobody near: said all the same.)
                self.fight_log(format!("{}: {}", self.who_name(who), crate::lang::tr(&a.does.name)));
            }
            self.aura_acts(who, &a, &near);
            self.aura_ignites(&a, &tiles);
        }
    }

    /// An aura that sets creatures alight does it to what can burn there too (a fire elemental's Fire Aura: "Creatures and flammable
    /// objects in the Emanation start burning").
    fn aura_ignites(&mut self, a: &StatAura, tiles: &[TilePos]) {
        if a.does.after.buff == Some(conditions::Buff::Burning) || a.does.after.buffs.contains(&conditions::Buff::Burning) {
            self.ignite_on(tiles);
        }
    }

    /// Whether `who` stands in an aura that gives its side heart (a hobgoblin captain's), its own too: Advantage on attack rolls and
    /// saving throws.
    pub(super) fn rallied(&self, who: Who) -> bool {
        let side = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).map(|f| f.side);
        self.live_auras(|a| a.rallies).iter().any(|(o, a)| *o == who || (side(*o) == side(who) && self.stands_on(who, &self.aura_tiles(*o, &a.does))))
    }

    /// The tiles auras make Difficult Terrain for `who` (a gibbering mouther's ground: not for itself, nor for one that flies).
    pub(super) fn aura_rough(&self, who: Who) -> HashSet<TilePos> {
        let list = self.live_auras(|a| a.difficult);
        if list.is_empty() || self.who_flies(who) {
            return HashSet::new();
        }
        list.iter().filter(|(o, _)| *o != who).flat_map(|(o, a)| self.aura_tiles(*o, &a.does)).collect()
    }

    /// What it costs the AI's `who` to end its walk with its feet on a tile, in feet of walking: the harmful auras there that take it, its own
    /// side's before a foe's, and allies its own aura would harm from there.
    pub(super) fn aura_costs(&self, who: Who, side: Side) -> impl Fn(TilePos) -> i32 + '_ {
        let harms = |a: &StatAura| a.when.iter().any(|w| *w != AuraWhen::Dies) && !a.does.name.is_empty();
        let mut lists: Vec<(Vec<TilePos>, i32)> = Vec::new();
        let mut own: Vec<(i32, Vec<Who>)> = Vec::new();
        for (o, a) in self.live_auras(harms) {
            let ally = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| f.side == side);
            if o == who {
                let r = (a.does.area.map_or(0, |x| x.feet) / 5) as i32;
                let near = self.fight.iter().flat_map(|c| &c.order).filter(|f| !f.out && !f.down && f.side == side && self.aura_takes(who, &a, f.who)).map(|f| f.who).collect();
                own.push((r, near));
            } else if self.aura_takes(o, &a, who) {
                lists.push((self.aura_tiles(o, &a.does), if ally(o) { KEEPS_OFF.0 } else { KEEPS_OFF.1 }));
            }
        }
        let n = self.space_n(who);
        move |t| {
            let at = crate::srd::combat::space_anchor(t, n);
            let space = crate::srd::combat::footprint(at, n);
            let stood: i32 = lists.iter().filter(|(tiles, _)| space.iter().any(|p| tiles.contains(p))).map(|x| x.1).sum();
            let near = |r: i32, w: Who| crate::srd::combat::space_dist(at, n, self.space_anchor(w), self.space_n(w)) <= r;
            stood + own.iter().map(|(r, whom)| whom.iter().filter(|w| near(*r, **w)).count() as i32 * KEEPS_OFF.1).sum::<i32>()
        }
    }

    /// Draws the auras of the fight on the ground (world space), as lasting areas are drawn: heat red, a stench or a fear green, hard
    /// ground brown, heart gold. Not those of a foe nobody sees.
    pub(in crate::runtime) fn draw_auras(&self) {
        let ts = self.ts();
        for (who, a) in self.live_auras(|a| a.when != [AuraWhen::Dies]) {
            if who.npc().is_some_and(|uid| self.unseen_foe(uid)) {
                continue;
            }
            let col = if !a.does.dice.is_empty() {
                Color::new(1.0, 0.42, 0.2, 0.17)
            } else if a.rallies {
                Color::new(1.0, 0.85, 0.4, 0.14)
            } else if a.difficult {
                Color::new(0.45, 0.3, 0.15, 0.25)
            } else {
                Color::new(0.55, 0.8, 0.3, 0.13)
            };
            let tiles: HashSet<TilePos> = self.aura_tiles(who, &a.does).into_iter().collect();
            for t in &tiles {
                // (On a pier or a bridge: on its top.)
                let r = self.on_deck(Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts));
                draw_rectangle(r.x, r.y, r.w, r.h, col);
                // (Its edge, so that it is seen where it ends.)
                let edge = Color { a: 0.5, ..col };
                for (d, x, y, w, h) in [((-1, 0), 0.0, 0.0, 1.5, r.h), ((1, 0), r.w - 1.5, 0.0, 1.5, r.h), ((0, -1), 0.0, 0.0, r.w, 1.5), ((0, 1), 0.0, r.h - 1.5, r.w, 1.5)] {
                    if !tiles.contains(&(t.0 + d.0, t.1 + d.1)) {
                        draw_rectangle(r.x + x, r.y + y, w, h, edge);
                    }
                }
            }
        }
    }

    /// `auras=` for `status`: `creature:Name:tiles` for each aura of the fight that is there now, a death burst waiting too (`-` without).
    pub(in crate::runtime) fn auras_status(&self) -> String {
        let list: Vec<String> = self.live_auras(|_| true).iter().map(|(w, a)| format!("{}:{}:{}", self.who_key(*w), a.does.name.replace(' ', "_"), self.aura_tiles(*w, &a.does).len())).collect();
        if list.is_empty() { "-".into() } else { list.join(",") }
    }
}
