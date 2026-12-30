//! Monsters' special abilities in fights (`StatBlock::actions` / `legendary` / `regeneration` /
//! `pack_tactics` / `legendary_resistance`): save actions (a dragon's breath: an area, a save,
//! damage, a condition) run as a spell of their own through `resolve_spell`, recharge on a d6 at
//! the start of the monster's turns or count uses a day; legendary actions at the end of other
//! creatures' turns; Legendary Resistance turns failed saves; Regeneration heals at the start of
//! its turns unless fire (or what stops it) hit it, and keeps a troll from dying at 0 hit points;
//! Pack Tactics gives advantage next to an ally.

use std::collections::BTreeMap;

use super::{CastAt, Game, Side, Who};
use crate::skills::{Shape, SpellCast, SpellDef, SpellPart, SpellRange};
use crate::srd::conditions::{self, Condition};
use crate::srd::{StatAction, TargetState};

/// A monster's fight state: spent recharge actions, uses, legendary points, Legendary
/// Resistance used, regeneration.
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct MonsterFx {
    /// Recharge actions used (back on a d6 at the start of its turns).
    pub spent: Vec<String>,
    /// Uses of actions with uses a day (and once-a-fight actions without damage).
    pub used: BTreeMap<String, u32>,
    /// Who saved against an action that such a one is immune to from then on (`StatAction::immune_saved`), by the action's name.
    pub safe: Vec<(String, Who)>,
    pub legendary_left: u32,
    /// Its legendary points were given (at its first turn, or the first chance to use them).
    pub legendary_set: bool,
    /// The legendary actions it can't take again before its next turn (`StatLegendary::once`).
    pub legendary_taken: Vec<String>,
    pub resist_used: u32,
    /// It took what stops its regeneration since its last turn.
    pub regen_blocked: bool,
    /// At 0 hit points, waiting to regenerate at the start of its turn (a troll).
    pub regen_down: bool,
    /// Who brought it to 0 hit points: a death that comes later (a failed death save, fire on a troll that lies there)
    /// counts as that one's kill (`factions.rs`).
    pub felled_by: Option<Who>,
    /// Whom it swallowed on this turn of its own (`swallow.rs`).
    pub gulped: Vec<Who>,
    /// The damage it took this turn from those inside it, by whom.
    pub from_inside: Vec<(Who, i32)>,
}

impl Game {
    fn mon(&self, who: Who) -> Option<&MonsterFx> {
        self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| &f.mon)
    }

    fn mon_mut(&mut self, who: Who) -> Option<&mut MonsterFx> {
        self.fight.as_mut().and_then(|c| c.fighter_mut(who)).map(|f| &mut f.mon)
    }

    /// The spell a save action is made as: its area or target, the save, the damage (the DC comes from `action_dc` while it
    /// resolves, the condition and what follows from `action`: `lay_effect`).
    pub(in crate::runtime) fn action_spell(&self, a: &StatAction) -> SpellDef {
        self.action_spell_in(a, 0)
    }

    /// [`Self::action_spell`], a spell it casts in mode `k` (a Command's word).
    fn action_spell_in(&self, a: &StatAction, k: usize) -> SpellDef {
        // (One that casts a spell, a vampire's Charm: the spell itself, against the action's DC, as long as it says.)
        if let Some(mut d) = self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty()).map(|d| d.in_mode(k)) {
            d.components = String::new();
            if a.rounds > 0 {
                (d.duration_rounds, d.duration) = (a.rounds, String::new());
            }
            return d;
        }
        let mut d = SpellDef::fresh(&format!("action:{}", a.name));
        d.name = a.name.clone();
        d.level = 0;
        d.casting = SpellCast::Action;
        d.components = String::new();
        d.area = a.area;
        d.range = match a.area.map(|x| x.shape) {
            Some(Shape::Cone | Shape::Line) => SpellRange::Caster,
            Some(_) if a.around => SpellRange::Caster,
            _ => SpellRange::Feet(a.range_ft.max(5)),
        };
        // (A concentration without an end of its own, a harpy's song: an hour of it.)
        d.concentration = a.concentration;
        d.duration_rounds = if a.concentration && a.rounds == 0 { 600 } else { a.rounds };
        d.duration = String::new();
        d.parts = if a.no_save { Vec::new() } else { vec![SpellPart::Save { ability: a.save, half: a.half, fought: false }] };
        if a.kill_hp > 0 {
            d.parts.push(SpellPart::Kill { hp: a.kill_hp, falls: a.kill_falls });
        }
        if !a.dice.is_empty() {
            d.parts.push(SpellPart::Damage { by_level: vec![(0, a.dice.clone())], damage_type: a.damage_type });
        }
        d.parts.extend(a.extra.iter().map(|x| SpellPart::Damage { by_level: vec![(0, x.dice.clone())], damage_type: x.damage_type }));
        if !a.max_hp.is_none() {
            d.parts.push(SpellPart::LowerMaxHp { loss: a.max_hp.clone() });
        }
        if a.pull_ft > 0 {
            d.parts.push(SpellPart::Push { feet: a.pull_ft, toward: true, per_mod: 0 });
        }
        if a.push_on_save {
            d.parts.push(SpellPart::OnSave);
        }
        if a.push_ft > 0 {
            d.parts.push(SpellPart::Push { feet: a.push_ft, toward: false, per_mod: 0 });
        }
        d
    }

    /// The slot level the spell of action `a` is cast at (0: it casts none).
    fn action_slot(&self, a: &StatAction) -> u32 {
        self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty()).map_or(0, |d| if d.level == 0 { 0 } else { a.spell_level.max(d.level) })
    }

    /// Whether `who` can use save action `a` now: recharged, uses left (a condition-only one
    /// without recharge once a fight: those who saved are safe from it).
    fn action_ready(&self, who: Who, a: &StatAction) -> bool {
        let Some(m) = self.mon(who) else { return false };
        // (One that casts a spell the project hasn't got does nothing.)
        if m.spent.contains(&a.name) || (!a.spell.is_empty() && self.project.db.spell(&a.spell).is_none()) {
            return false;
        }
        // (Concentrating on another spell, it keeps that one; and it isn't cast twice on itself.)
        let holds = self.concentration_of(who).is_some();
        if self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty()).is_some_and(|d| (d.concentration && holds) || (a.on_itself && self.who_conditions(who).iter().any(|x| x.source.starts_with(&format!("{}@", d.id))))) {
            return false;
        }
        if a.in_water && !self.in_water(who) {
            return false;
        }
        // (A jump takes 5 feet of its movement.)
        if a.leaps && self.fight.as_ref().is_some_and(|c| c.turn.moved + 5 > c.turn.speed) {
            return false;
        }
        // (No room inside for another.)
        if a.swallow.as_ref().is_some_and(|s| !self.has_room(who, s)) {
            return false;
        }
        let used = m.used.get(&a.name).copied().unwrap_or(0);
        if a.per_day > 0 {
            return used < a.per_day;
        }
        // (A song goes on while the singer concentrates: it isn't begun anew.)
        if a.concentration && self.concentration_of(who).is_some_and(|c| c.starts_with(&format!("{}{}@", conditions::ACTION, a.name))) {
            return false;
        }
        if a.recharge == 0 && a.dice.is_empty() && !a.at_will && !a.immune_saved && a.swallow.is_none() {
            return used == 0;
        }
        true
    }

    /// Whether save action `a` of `who` can be used on `target`: its size, and what the action asks of it (held in `who`'s
    /// grapple, charmed by it), its side, its type, and whether it is immune to it since it saved.
    pub(super) fn action_takes(&self, who: Who, a: &StatAction, target: Who) -> bool {
        let spell = self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty());
        if a.foes_only && self.willing(who, target) {
            return false;
        }
        if !a.only_types.is_empty() || !a.not_types.is_empty() {
            let kind = self.who_kind(target);
            if crate::skills::type_matches(&kind, &a.not_types) || (!a.only_types.is_empty() && !crate::skills::type_matches(&kind, &a.only_types)) {
                return false;
            }
        }
        if a.rusts && self.rusts_at(target).is_none() {
            return false;
        }
        if a.immune_saved && self.mon(who).is_some_and(|m| m.safe.iter().any(|(n, w)| *n == a.name && *w == target)) {
            return false;
        }
        a.max_size.is_none_or(|z| self.who_size(target) <= z) && spell.is_none_or(|d| d.allows_type(&self.who_kind(target))) && (a.only_on.is_empty() || a.only_on.iter().any(|s| self.is_in_state(who, a, *s, target)))
    }

    /// Whether `target` is what action `a` of `who`'s asks for.
    fn is_in_state(&self, who: Who, a: &StatAction, state: TargetState, target: Who) -> bool {
        let list = self.who_conditions(target);
        match state {
            TargetState::Willing => self.willing(who, target),
            TargetState::Grappled => conditions::has(list, Condition::Grappled),
            TargetState::Restrained => conditions::has(list, Condition::Restrained),
            TargetState::Incapacitated => !conditions::can_act(list),
            TargetState::GrappledByIt => conditions::has(list, Condition::Grappled) && conditions::origin_of(list, Condition::Grappled) == self.who_tag(who),
            TargetState::CharmedByIt => self.charmed_by(target) == Some(who),
            TargetState::Unaffected => !self.under_action(who, a, target),
            TargetState::SeesIt => self.can_see(target, who),
            TargetState::Frightened => conditions::has(list, Condition::Frightened),
        }
    }

    /// `target` made its save against `who`'s action `a`: with `immune_saved` it is safe from it from then on.
    pub(super) fn saved_against(&mut self, who: Who, a: &StatAction, target: Who) {
        if !a.immune_saved {
            return;
        }
        if let Some(m) = self.mon_mut(who) {
            m.safe.push((a.name.clone(), target));
        }
    }

    /// `who` lets go of `target` and throws it up to `feet` (`StatAction::fling_ft`): beside another foe it sees in that range, the
    /// nearest to it, else as far off as it can. Whoever it comes down on, to make the save with it.
    fn fling(&mut self, who: Who, side: Side, target: Who, feet: u32) -> Vec<Who> {
        let r = (feet / 5).max(1) as i32;
        let n = self.space_n(target);
        let taken: Vec<crate::grid::TilePos> = self.fighter_tiles(target).into_iter().map(|(_, _, p)| p).collect();
        let (a, wide) = (self.space_anchor(who), self.space_n(who));
        // (A space on the ground it fits in, nobody's.)
        let spots: Vec<(crate::grid::TilePos, Vec<crate::grid::TilePos>)> = (a.1 - r..a.1 + wide + r)
            .flat_map(|y| (a.0 - r..a.0 + wide + r).map(move |x| (x, y)))
            .filter(|t| self.dist_to(who, *t) <= r && self.tile_obscured(who, *t).0 != super::vision::Obscured::Heavy && self.chasm_in_space(*t, n).is_none())
            .filter_map(|t| self.space_for(t, n, false).filter(|s| !s.1 && !s.0.iter().any(|p| taken.contains(p))).map(|s| (t, s.0)))
            .filter(|(t, _)| self.clear_way(who, *t))
            .collect();
        let foes: Vec<Who> = self.ai_foes(who, side).into_iter().filter(|w| *w != target && self.can_see(who, *w) && !self.fight.as_ref().and_then(|c| c.fighter(*w)).is_some_and(|f| f.down)).collect();
        let beside = |s: &[crate::grid::TilePos], w: Who| s.iter().map(|p| self.dist_to(w, *p)).min().unwrap_or(99) <= 1;
        let hit = spots.iter().filter_map(|(t, s)| foes.iter().copied().filter(|w| beside(s, *w)).min_by_key(|w| self.who_dist(who, *w)).map(|w| (*t, w))).min_by_key(|(t, w)| (self.who_dist(who, *w), self.dist_to(who, *t)));
        let Some((to, on)) = hit.map(|(t, w)| (t, Some(w))).or_else(|| spots.iter().max_by_key(|(t, _)| self.dist_to(who, *t)).map(|(t, _)| (*t, None))) else { return Vec::new() };
        if let Some(l) = self.who_conditions_mut(target) {
            conditions::end_grapple(l);
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)).filter(|f| f.grappling == Some(target)) {
            f.grappling = None;
        }
        let was = self.who_space(target);
        self.put_space(target, to, n);
        let now = self.who_space(target);
        let far = self.dist_to(who, to) * 5;
        self.fight_log(format!("{}: {} {}", self.who_name(target), crate::lang::tr_ui("thrown"), crate::lang::feet(far as f32)));
        self.areas_on_way(target, &[was, now], false);
        on.into_iter().collect()
    }

    /// Whether `target` is under what `who`'s action `a` does (`action:Weakening Breath@130`).
    pub(super) fn under_action(&self, who: Who, a: &StatAction, target: Who) -> bool {
        let source = format!("{}{}@{}", conditions::ACTION, a.name, self.who_tag(who));
        self.who_conditions(target).iter().any(|x| x.source == source)
    }

    /// The AI's Hasten this turn (a clay golem's): the Bonus Action, before it moves or strikes, for the way to a foe and the further
    /// attack. True when it used it.
    fn ai_haste_step(&mut self, me: Who, b: &crate::srd::StatBlock, foes: &[Who]) -> bool {
        let fresh = self.fight.as_ref().is_some_and(|c| !c.turn.bonus && !c.turn.attacked && !c.turn.action && !c.turn.ai_walked);
        let Some(a) = b.actions.iter().find(|a| a.dashes && !a.legendary_only && self.action_open(a) && self.action_ready(me, a)).filter(|_| fresh && !foes.is_empty()) else { return false };
        let (speed, name) = (self.who_speed_now(me), self.who_name(me));
        if let Some(c) = &mut self.fight {
            *(if a.bonus { &mut c.turn.bonus } else { &mut c.turn.action }) = true;
            c.turn.dash(speed);
            c.turn.disengaged = true;
            c.turn.attacks_left += a.more_attacks;
            if let Some(p) = c.turn.multi.iter_mut().find(|p| !p.attacks.is_empty()) {
                p.times += a.more_attacks;
            }
        }
        self.fight_log(format!("{name}: {}", crate::lang::tr(&a.name)));
        self.count_use(me, a);
        true
    }

    /// Action `a` of `who`'s is used: to be recharged, or counted.
    fn count_use(&mut self, who: Who, a: &StatAction) {
        if let Some(m) = self.mon_mut(who) {
            if a.recharge > 0 {
                m.spent.push(a.name.clone());
            }
            *m.used.entry(a.name.clone()).or_default() += 1;
        }
    }

    /// Whether `who` has a ready save action for which it must hold its target first (a vampire's Bite): the AI grapples then.
    pub(super) fn ai_needs_hold(&self, who: Who) -> bool {
        let by = [TargetState::Grappled, TargetState::GrappledByIt];
        self.who_block(who).is_some_and(|b| by.iter().any(|s| super::multi::asks_for(&b, *s).any(|a| self.action_open(a) && self.action_ready(who, a))))
    }

    /// Whom of `foes` a ready save action of `who`'s that asks something of its target can take now, wherever they stand, and how
    /// near it must be (tiles): whom a succubus has charmed. The AI walks up to them.
    pub(super) fn ai_prey(&self, who: Who, foes: &[Who]) -> (Vec<Who>, i32) {
        let Some(b) = self.who_block(who) else { return (Vec::new(), 0) };
        let up = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| !f.down && !f.out);
        let ready = b.actions.iter().filter(|a| !a.only_on.is_empty() && a.area.is_none() && !a.legendary_only && self.action_open(a) && self.action_ready(who, a));
        ready.map(|a| (foes.iter().copied().filter(|w| up(*w) && self.action_takes(who, a, *w)).collect::<Vec<_>>(), (a.range_ft / 5).max(1) as i32)).find(|x| !x.0.is_empty()).unwrap_or_default()
    }

    /// The point a save action aims at that catches the most foes and none of `who`'s side
    /// (`None` when it catches no foe).
    fn action_aim(&self, who: Who, side: Side, a: &StatAction) -> Option<(CastAt, Vec<Who>)> {
        if a.on_itself {
            return Some((CastAt::On(who), vec![who]));
        }
        let d = self.action_spell(a);
        let c = self.fight.as_ref()?;
        let order: Vec<(Who, Side, bool)> = c.order.iter().filter(|f| !f.out).map(|f| (f.who, f.side, f.down)).collect();
        let seen: Vec<Who> = order.iter().filter(|(w, s, down)| *s != side && !*down && self.can_see(who, *w)).map(|x| x.0).collect();
        let mut points: Vec<CastAt> = if a.around { vec![CastAt::Tile(self.who_tile(who))] } else { seen.iter().map(|w| CastAt::On(*w)).collect() };
        // (A line: between two foes too, where it catches both.)
        if !points.is_empty() {
            points.extend(self.line_aims(who, &d));
        }
        let mut best: Option<(CastAt, Vec<Who>)> = None;
        for at in points {
            let Ok((mut hit, _)) = self.spell_targets(who, &d, self.action_slot(a), at) else { continue };
            hit.retain(|w| self.action_takes(who, a, *w));
            let foes: Vec<Who> = hit.iter().copied().filter(|w| order.iter().any(|(o, s, down)| o == w && *s != side && !*down) && (a.around || seen.contains(w))).collect();
            let allies = hit.iter().filter(|w| order.iter().any(|(o, s, _)| o == *w && *s == side)).count();
            if !foes.is_empty() && allies == 0 && best.as_ref().is_none_or(|b| foes.len() > b.1.len()) {
                best = Some((at, foes));
            }
        }
        best
    }

    /// Every way `who` can turn a line of spell `d`: the tiles as far off as it is long, all round (none for another shape). One
    /// straight at a foe may miss the foe beside it that a slightly turned one catches too.
    pub(super) fn line_aims(&self, who: Who, d: &SpellDef) -> Vec<CastAt> {
        let Some(area) = d.area.filter(|a| a.shape == Shape::Line && d.range == SpellRange::Caster) else { return Vec::new() };
        let (a, n) = (self.space_anchor(who), self.space_n(who));
        let r = (area.feet / 5).max(1) as i32;
        let (x0, y0, x1, y1) = (a.0 - r, a.1 - r, a.0 + n - 1 + r, a.1 + n - 1 + r);
        (x0..=x1).flat_map(|x| [(x, y0), (x, y1)]).chain((y0 + 1..y1).flat_map(|y| [(x0, y), (x1, y)])).map(CastAt::Tile).collect()
    }

    /// Uses save action `a` of `who` at `at`: the targets save, the damage and condition land, the
    /// action is spent (recharge) or counted (uses).
    pub(super) fn use_action(&mut self, who: Who, a: &StatAction, at: CastAt) {
        // (A Command: the word that serves, for the one it is aimed at.)
        let mode = match (self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty()).cloned(), at) {
            (Some(whole), CastAt::On(w)) => self.ai_mode(who, &whole, w),
            _ => 0,
        };
        let (d, slot) = (self.action_spell_in(a, mode), self.action_slot(a));
        let Ok((mut targets, point)) = self.spell_targets(who, &d, slot, at) else { return };
        targets.retain(|w| self.action_takes(who, a, *w));
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr(&a.name)));
        if let (Some(&t), true, Some(side)) = (targets.first(), a.fling_ft > 0, self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| f.side)) {
            let more = self.fling(who, side, t, a.fling_ft);
            targets.extend(more);
        }
        if d.area.is_some() {
            let tiles = self.area_tiles(who, &d, point);
            if let Some(c) = &mut self.fight {
                c.covered = (tiles, super::COVERED);
            }
        }
        self.resolving.action_dc = Some(a.dc);
        self.resolving.action = Some(a.clone());
        self.resolve_spell(who, &d, slot, &targets, Some(point));
        self.resolving.action_dc = None;
        self.resolving.action = None;
        if !a.spell.is_empty() {
            self.spell_impact(&d, crate::grid::feet_spot(point, self.ts()));
        }
        if a.leaps {
            if let Some(c) = &mut self.fight {
                c.turn.moved += 5;
            }
            self.leaps_beside(who, at);
        }
        if a.whirl_ft > 0 || a.darkness {
            self.start_action_area(who, a, point);
        }
        if a.breaks_concentration {
            for t in targets.iter().filter(|t| self.concentration_of(**t).is_some()).copied().collect::<Vec<_>>() {
                self.end_concentration(t);
            }
        }
        self.count_use(who, a);
        if a.vanishes {
            self.settle_vanished();
        }
    }

    /// `who` regains as many hit points as its action's target took (`taken`) damage of `types` (a vampire's Bite).
    pub(super) fn regains_taken(&mut self, who: Who, types: &[crate::srd::DamageType], taken: &super::Taken) {
        let n: i32 = taken.iter().filter(|x| x.1.is_some_and(|t| types.contains(&t))).map(|x| x.0).sum();
        let (hp, max) = self.who_hp(who);
        if n > 0 && hp > 0 && hp < max {
            self.combat_heal(who, n);
            let got = self.who_hp(who).0 - hp;
            if got > 0 {
                self.fight_log(format!("{}: +{got} HP", self.who_name(who)));
            }
        }
    }

    /// The AI's save action this turn (its action, or its Bonus Action: a basilisk's gaze): the best ready one that catches a
    /// foe and no ally, the one catching the most foes first. True when it used one.
    pub(super) fn ai_action_step(&mut self, me: Who, side: Side) -> bool {
        let Some((action, bonus)) = self.fight.as_ref().map(|c| (c.turn.action, c.turn.bonus)) else { return false };
        let Some(b) = self.who_block(me).filter(|b| !b.actions.is_empty()) else { return false };
        if action && bonus && b.multiattack_of.is_empty() {
            return false;
        }
        let foes = self.ai_foes(me, side);
        if self.ai_haste_step(me, &b, &foes) {
            return true;
        }
        let mut hits = None;
        let mut best: Option<(StatAction, CastAt, usize)> = None;
        for a in b.actions.iter().filter(|a| !a.legendary_only && !a.dashes && self.action_open(a) && self.action_ready(me, a)) {
            // (A vampire's Charm: only for the Bite that follows on it, and not while it has somebody to bite.)
            if self.charms_for_nothing(me, &b, a, &foes) {
                continue;
            }
            let Some((at, caught)) = self.action_aim(me, side, a) else { continue };
            let hits = *hits.get_or_insert_with(|| self.ai_can_hit(me, side));
            if self.action_worth(me, a, &caught, hits) && best.as_ref().is_none_or(|x| caught.len() > x.2) {
                best = Some((a.clone(), at, caught.len()));
            }
        }
        let Some((a, at, _)) = best else { return false };
        if let Some(c) = &mut self.fight {
            if a.bonus {
                c.turn.bonus = true;
            } else {
                c.turn.used(crate::srd::MultiUse::Action(&a.name));
            }
        }
        self.use_action(me, &a, at);
        true
    }

    /// Whether action `a` of `me`'s casts a charm that serves nothing now: no action open this turn asks for one it has charmed,
    /// somebody is there to take already, or all of `foes` in reach are charmed or can't be.
    fn charms_for_nothing(&self, me: Who, b: &crate::srd::StatBlock, a: &StatAction, foes: &[Who]) -> bool {
        let charm = self.project.db.spell(&a.spell).filter(|_| !a.spell.is_empty()).is_some_and(|d| d.parts.iter().any(|p| matches!(p, SpellPart::Condition { condition: Condition::Charmed, .. })));
        if !charm {
            return false;
        }
        let serves = super::multi::asks_for(b, TargetState::CharmedByIt).any(|x| self.action_open(x) && self.action_ready(me, x));
        !serves || !self.ai_prey(me, foes).0.is_empty()
    }

    /// Whether the AI's `me` can attack a foe this turn: from where it stands, or after the walk it still has.
    pub(super) fn ai_can_hit(&self, me: Who, side: Side) -> bool {
        let foes = self.ai_foes(me, side);
        let specs: Vec<super::AttackSpec> = self.ai_specs(me, &foes).into_iter().filter(|s| self.attack_fits(me, s)).collect();
        foes.iter().any(|f| specs.iter().any(|s| self.harmed_by(*f, s) && self.can_attack(me, *f, s).is_ok())) || self.melee_reachable(me, &specs, &foes, true)
    }

    /// How near a foe must be (tiles) for a ready save action of `who`'s this turn; 0: it has none.
    pub(super) fn ai_action_range(&self, who: Who, foes: &[Who]) -> i32 {
        let Some(b) = self.who_block(who) else { return 0 };
        let ready = b.actions.iter().filter(|a| !a.legendary_only && !a.dashes && self.action_open(a) && self.action_ready(who, a) && !self.charms_for_nothing(who, &b, a, foes));
        ready.filter(|a| foes.iter().any(|f| self.action_takes(who, a, *f))).map(|a| (a.range_ft.max(a.area.map_or(0, |x| x.feet)) / 5).max(1) as i32).max().unwrap_or(0)
    }

    /// The start of a monster's turn: its legendary points back, spent actions recharging on a
    /// d6, regeneration (getting up from 0 hit points, or dying there when fire stopped it).
    pub(super) fn monster_turn_start(&mut self, who: Who) {
        let Some(b) = self.who_block(who).filter(|b| !b.actions.is_empty() || b.legendary_points > 0 || b.regeneration.is_some()) else { return };
        let name = self.who_name(who);
        let spent = self.mon(who).map(|m| m.spent.clone()).unwrap_or_default();
        let mut back = Vec::new();
        for s in &spent {
            let need = b.actions.iter().find(|a| a.name == *s).map_or(7, |a| a.recharge);
            let d6 = crate::srd::dice::die(6);
            if d6 >= need {
                back.push(s.clone());
                self.fight_log(format!("{name}: {} {} ({d6})", crate::lang::tr(s), crate::lang::tr_ui("recharges")));
            }
        }
        if let Some(m) = self.mon_mut(who) {
            m.spent.retain(|s| !back.contains(s));
            (m.legendary_left, m.legendary_set) = (b.legendary_points, true);
            m.legendary_taken.clear();
        }
        let Some(r) = b.regeneration else { return };
        let (blocked, down) = self.mon(who).map_or((false, false), |m| (m.regen_blocked, m.regen_down));
        if let Some(m) = self.mon_mut(who) {
            m.regen_blocked = false;
        }
        if down {
            if blocked {
                self.dies(who);
                return;
            }
            if let Some(m) = self.mon_mut(who) {
                m.regen_down = false;
            }
            self.combat_heal(who, r.hp);
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("regenerates and gets up")));
        } else if !blocked {
            let (hp, max) = self.who_hp(who);
            if hp > 0 && hp < max {
                self.combat_heal(who, r.hp);
                self.fight_log(format!("{name} {} {}", crate::lang::tr_ui("regenerates"), r.hp.min(max - hp)));
            }
        }
    }

    /// The start of `who`'s turn: the damage it deals to those it holds, engulfed or keeps in its vortex (`ActiveCondition::on_source_turn`;
    /// a gelatinous cube: "takes 10 (3d6) Acid damage at the start of each of the cube's turns").
    pub(super) fn damage_on_own_turn(&mut self, who: Who) {
        let tag = self.who_tag(who);
        let Some(c) = &self.fight else { return };
        for w in c.order.iter().filter(|f| !f.out).map(|f| f.who).collect::<Vec<_>>() {
            let due: Vec<(String, conditions::Ongoing)> = self.who_conditions(w).iter().filter(|a| a.on_source_turn && a.by == tag).filter_map(|a| Some((a.source.clone(), a.ongoing.clone()?))).collect();
            for (source, o) in due {
                let n = super::roll_damage(&o.dice, false);
                self.damage_said_of(format!("{}: {} ", self.who_name(w), self.source_name(&source)), w, &[(n, o.damage_type)], Some(who), crate::srd::HitKind::Plain);
            }
        }
    }

    /// Damage of these types reached `who`: what stops its regeneration stops it.
    pub(super) fn regeneration_hit(&mut self, who: Who, types: &[Option<crate::srd::DamageType>]) {
        let stops = self.who_block(who).and_then(|b| b.regeneration).is_some_and(|r| types.iter().flatten().any(|t| r.stopped_by.contains(t)));
        if stops {
            if let Some(m) = self.mon_mut(who) {
                m.regen_blocked = true;
            }
        }
    }

    /// A monster that regenerates back from 0 hit points (a troll) falls instead of dying. True
    /// when it did.
    pub(super) fn regeneration_falls(&mut self, who: Who) -> bool {
        if !self.who_block(who).and_then(|b| b.regeneration).is_some_and(|r| r.revives) {
            return false;
        }
        let name = self.who_name(who);
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.down = true;
            f.mon.regen_down = true;
            f.mon.felled_by = self.resolving.killer;
        }
        self.fight_log(format!("{name} {}", crate::lang::tr_ui("falls, still twitching")));
        true
    }

    /// A monster at 0 hit points that will get up again (its regeneration not stopped): the
    /// fight isn't over while it lies there.
    pub(super) fn regenerating_down(&self, who: Who) -> bool {
        self.mon(who).is_some_and(|m| m.regen_down && !m.regen_blocked)
    }

    /// At the end of a creature's turn: one legendary action of a legendary monster (not the one
    /// whose turn it was) with points left: an attack on a foe in reach, else a save action that
    /// catches a foe.
    pub(super) fn legendary_step(&mut self, ended: Who) {
        // (Its points from the start of the fight, before its first turn too.)
        let fresh: Vec<Who> = self.fight.as_ref().map(|c| c.order.iter().filter(|f| !f.mon.legendary_set).map(|f| f.who).collect()).unwrap_or_default();
        for w in fresh {
            let points = self.who_block(w).map_or(0, |b| b.legendary_points);
            if let Some(m) = self.mon_mut(w) {
                (m.legendary_left, m.legendary_set) = (points, true);
            }
        }
        let Some(c) = &self.fight else { return };
        let ready: Vec<(Who, Side)> = c.order.iter().filter(|f| f.who != ended && !f.out && !f.down && f.mon.legendary_left > 0).map(|f| (f.who, f.side)).collect();
        for (who, side) in ready {
            if !conditions::can_act(self.who_conditions(who)) || self.indifferent(who) {
                continue;
            }
            let Some(b) = self.who_block(who) else { continue };
            let left = self.mon(who).map_or(0, |m| m.legendary_left);
            let foes = self.ai_foes(who, side);
            let mut done = false;
            let taken = self.mon(who).map(|m| m.legendary_taken.clone()).unwrap_or_default();
            // (Those it hasn't taken this round before the others.)
            let mut list: Vec<_> = b.legendary.iter().filter(|l| l.cost.max(1) <= left && !(l.once && taken.contains(&l.name))).collect();
            list.sort_by_key(|l| taken.contains(&l.name));
            for l in list {
                if !l.attack.is_empty() {
                    let Some(spec) = self.attack_specs(who).into_iter().find(|s| s.name == l.attack) else { continue };
                    let Some(target) = foes.iter().copied().find(|f| !spec.ranged && self.who_dist(who, *f) <= spec.reach.max(1)) else { continue };
                    let name = self.who_name(who);
                    self.fight_log(format!("{name}: {} ({})", crate::lang::tr(&l.name), crate::lang::tr_ui("legendary action")));
                    self.make_attack(who, target, &spec);
                    done = true;
                } else if let Some(a) = b.actions.iter().find(|a| a.name == l.action) {
                    // (A spell while it concentrates on another, ink out of the water: something else.)
                    if (!a.spell.is_empty() || a.in_water) && !self.action_ready(who, a) {
                        continue;
                    }
                    let Some((at, _)) = self.action_aim(who, side, a) else { continue };
                    self.use_action(who, a, at);
                    done = true;
                }
                if done {
                    if let Some(m) = self.mon_mut(who) {
                        m.legendary_left = m.legendary_left.saturating_sub(l.cost.max(1));
                        m.legendary_taken.push(l.name.clone());
                    }
                    break;
                }
            }
            if done {
                // (One legendary action at the end of each other creature's turn.)
                return;
            }
        }
    }

    /// Legendary Resistance: `who` failed a save; with uses left it succeeds instead. True when
    /// it did.
    pub(super) fn legendary_resist(&mut self, who: Who) -> bool {
        let Some(uses) = self.who_block(who).map(|b| b.legendary_resistance).filter(|u| *u > 0) else { return false };
        if self.mon(who).is_none_or(|m| m.resist_used >= uses) {
            return false;
        }
        if let Some(m) = self.mon_mut(who) {
            m.resist_used += 1;
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("Legendary Resistance turns the failed save")));
        true
    }

    /// Pack Tactics: `who` has it and an ally of its that can act stands next to `target`.
    pub(super) fn pack_tactics(&self, who: Who, target: Who) -> bool {
        if !self.who_block(who).is_some_and(|b| b.pack_tactics) {
            return false;
        }
        let Some(c) = &self.fight else { return false };
        let side = c.fighter(who).map(|f| f.side);
        c.order.iter().any(|f| f.who != who && Some(f.side) == side && !f.out && !f.down && conditions::can_act(self.who_conditions(f.who)) && self.who_dist(f.who, target) <= 1)
    }

    /// `monster_fx=` for status: `name:recharge(ACTIONS)|legendary N|resist N|regen(down|stopped)`.
    pub(in crate::runtime) fn monster_fx_status(&self) -> String {
        let Some(c) = &self.fight else { return "-".into() };
        let mut out = Vec::new();
        for f in c.order.iter().filter(|f| !f.out) {
            let Some(b) = self.who_block(f.who) else { continue };
            if b.actions.is_empty() && b.legendary_points == 0 && b.regeneration.is_none() && b.legendary_resistance == 0 {
                continue;
            }
            let mut parts = vec![self.who_key(f.who)];
            if !f.mon.spent.is_empty() {
                parts.push(format!("spent({})", f.mon.spent.iter().map(|s| s.replace(' ', "_")).collect::<Vec<_>>().join("+")));
            }
            if b.legendary_points > 0 {
                parts.push(format!("legendary{}", f.mon.legendary_left));
            }
            if b.legendary_resistance > 0 {
                parts.push(format!("resist{}", b.legendary_resistance.saturating_sub(f.mon.resist_used)));
            }
            if b.regeneration.is_some() {
                parts.push(format!("regen{}{}", if f.mon.regen_down { ":down" } else { "" }, if f.mon.regen_blocked { ":stopped" } else { "" }));
            }
            out.push(parts.join(":"));
        }
        if out.is_empty() {
            "-".into()
        } else {
            out.join(",")
        }
    }
}
