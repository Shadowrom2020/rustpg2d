//! Creatures that swallow others whole (`StatAction::swallow`: a giant toad, a purple worm, a kraken) and whom they have inside
//! (`Buff::Swallowed`): nothing passes between one inside and anybody else but the one that swallowed it ([`Game::parted`]), it is
//! carried along and not drawn, it is hurt where it is, and it gets out when the creature dies or throws it up, by a teleport, or
//! when the fight ends. Also the creature that is gone while it holds somebody (`StatAction::vanishes`: a ghost's Possession).

use super::{Game, TilePos, Who};
use crate::srd::conditions::{self, Buff, Condition, ConditionSpec};
use crate::srd::{StatAction, Swallow, SwallowHurts};

/// How far apart (tiles) two are between whom nothing passes, one of them inside a creature: beyond every reach and range.
const WALLED_OFF: i32 = 999;
/// How far (tiles) a free place is looked for beside the creature that one comes out of.
const OUT_WITHIN: i32 = 9;
/// The source of the *Apart* of a creature that is gone while it holds somebody (`StatAction::vanishes`).
const VANISHED: &str = "vanished";

impl Game {
    /// Whose inside `who` is in (`Buff::Swallowed`).
    pub(in crate::runtime) fn swallower(&self, who: Who) -> Option<Who> {
        conditions::swallowed_by(self.who_conditions(who)).and_then(|tag| self.who_of_tag(tag))
    }

    /// Whether `who` is inside a creature.
    pub(in crate::runtime) fn swallowed(&self, who: Who) -> bool {
        conditions::swallowed_by(self.who_conditions(who)).is_some()
    }

    /// Whom `who` has inside it.
    pub(in crate::runtime) fn inside_of(&self, who: Who) -> Vec<Who> {
        let Some(c) = &self.fight else { return Vec::new() };
        let tag = self.who_tag(who);
        c.order.iter().filter(|f| !f.out && f.who != who).map(|f| f.who).filter(|w| conditions::swallowed_by(self.who_conditions(*w)) == Some(tag.as_str())).collect()
    }

    /// Whether nothing `from` does reaches `to`: one of the two is out of the world (`Buff::Apart`) or inside a creature. Whoever is
    /// inside reaches the one that swallowed it, not the other way round (SRD 5.2.1: "Total Cover against attacks and other effects
    /// outside"; what the inside itself does to it is [`Game::inside_hurts`]).
    pub(in crate::runtime) fn parted(&self, from: Who, to: Who) -> bool {
        if from == to || !(self.apart(from) || self.apart(to)) {
            return false;
        }
        let away = conditions::buffs(self.who_conditions(from)).any(|b| *b == Buff::Apart);
        away || self.swallower(from) != Some(to)
    }

    /// Whether a creature is between the two: one of them is inside it, and it isn't the other.
    pub(super) fn walled_in(&self, from: Who, to: Who) -> bool {
        self.parted(from, to) && (self.swallowed(from) || self.swallowed(to))
    }

    /// The distance between two one of whom is inside a creature: none to that creature, too far for anything to everybody else. None:
    /// neither is.
    pub(super) fn inside_dist(&self, a: Who, b: Who) -> Option<i32> {
        if a == b || !(self.swallowed(a) || self.swallowed(b)) {
            return None;
        }
        Some(if self.swallower(a) == Some(b) || self.swallower(b) == Some(a) { 0 } else { WALLED_OFF })
    }

    /// The action `who` swallows with now, in the shape it is in.
    fn swallows(&self, who: Who) -> Option<Swallow> {
        self.who_block(who).and_then(|b| b.actions.iter().find_map(|a| a.swallow.clone()))
    }

    /// Whether `who` has room inside for another with `s`.
    pub(super) fn has_room(&self, who: Who, s: &Swallow) -> bool {
        self.inside_of(who).len() < s.holds.max(1) as usize
    }

    /// The attacks `who`, whose stat block is `b`, can't make with somebody inside it (`Swallow::no_attacks`: a giant toad's Bite).
    pub(super) fn mouth_full(&self, who: Who, b: &crate::srd::StatBlock) -> Vec<String> {
        let s = b.actions.iter().filter_map(|a| a.swallow.as_ref()).find(|s| !s.no_attacks.is_empty());
        s.filter(|_| !self.inside_of(who).is_empty()).map_or(Vec::new(), |s| s.no_attacks.clone())
    }

    /// How near a foe (tiles) `who` goes whose every attack is shut by whom it has inside (a giant toad's Bite): as near as those reach.
    /// 0: nothing is shut.
    pub(super) fn shut_reach(&self, who: Who) -> i32 {
        let Some(b) = self.who_block(who) else { return 0 };
        let full = self.mouth_full(who, &b);
        b.attacks.iter().filter(|a| full.contains(&a.name)).map(|a| (a.reach_ft.max(a.range_ft) / 5).max(1) as i32).max().unwrap_or(0)
    }

    /// `who` swallows `target` with its action `a`: the grapple is over, the conditions of the action are on it while it is inside.
    /// False: there is no room.
    pub(super) fn swallow(&mut self, who: Who, target: Who, a: &StatAction) -> bool {
        if who == target || self.swallowed(target) || !a.swallow.as_ref().is_some_and(|s| self.has_room(who, s)) {
            return false;
        }
        // (Whoever held it lets go, and it whom it held.)
        if let Some(l) = self.who_conditions_mut(target) {
            conditions::end_grapple(l);
        }
        self.release_grapple(target);
        for f in self.fight.iter_mut().flat_map(|c| &mut c.order).filter(|f| f.grappling == Some(target)) {
            f.grappling = None;
        }
        let tag = self.who_tag(who);
        let source = format!("{}{}@{tag}", conditions::ACTION, a.name);
        let gives: Vec<Condition> = a.condition.iter().chain(&a.after.also).copied().filter(|c| !self.immune_to_condition(target, *c)).collect();
        let Some(l) = self.who_conditions_mut(target) else { return false };
        for c in gives {
            // (One it has for good goes on after it is out.)
            if !l.iter().any(|a| a.condition == Some(c) && a.remaining.is_none()) {
                conditions::apply_from(l, &ConditionSpec::new(c, 0.0), &source);
                conditions::set_origin(l, c, &tag, 0);
            }
        }
        conditions::apply_from(l, &ConditionSpec::boon(Buff::Swallowed { mark: tag.clone() }, 0.0), &source);
        for f in self.fight.iter_mut().flat_map(|c| &mut c.order).filter(|f| f.who == who) {
            f.mon.gulped.push(target);
        }
        self.goes_along(target, who);
        let line = crate::lang::tr_ui("{} swallows {}").replacen("{}", &self.who_name(who), 1).replacen("{}", &self.who_name(target), 1);
        self.fight_log(line);
        true
    }

    /// `who`, inside `by`, is where that one is.
    fn goes_along(&mut self, who: Who, by: Who) {
        let at = self.who_pos(by);
        match self.who_index(who) {
            None => {
                let p = self.player_mut();
                (p.pos, p.move_target, p.moving) = (at, None, false);
            }
            Some(i) => {
                let b = &mut self.loaded.entities[i].body;
                (b.pos, b.move_target, b.moving) = (at, None, false);
            }
        }
    }

    /// Those inside a creature go where it goes; whoever is inside nobody any more (the creature dead, gone, in another shape) is out.
    /// Asked once a frame and as a turn begins.
    pub(super) fn settle_inside(&mut self) {
        let Some(c) = &self.fight else { return };
        let list: Vec<(Who, bool)> = c.order.iter().filter(|f| self.swallowed(f.who)).map(|f| (f.who, f.out)).collect();
        for (who, dead) in list {
            let by = self.swallower(who).filter(|b| self.fight.as_ref().and_then(|c| c.fighter(*b)).is_some_and(|f| !f.out) && self.swallows(*b).is_some());
            // (Out of the world by a spell of its own, Blink: inside nothing either.)
            let away = conditions::buffs(self.who_conditions(who)).any(|b| *b == Buff::Apart);
            match by {
                Some(b) if !dead && !away => self.goes_along(who, b),
                _ => self.comes_out(who, !dead),
            }
        }
    }

    /// `who` is out of the creature it was in, on the free tile nearest to it; `prone`: as whoever is thrown up or crawls out of a dead
    /// one lands (not a dead one itself).
    fn comes_out(&mut self, who: Who, prone: bool) {
        let by = self.swallower(who);
        if !self.lets_loose(who) {
            return;
        }
        let was = self.who_space(who);
        let (at, n, fly) = (self.who_tile(who), self.space_n(who), self.who_flies(who));
        let taken: Vec<TilePos> = self.fighter_tiles(who).into_iter().map(|x| x.2).collect();
        // (Beside the creature, a dead one too: in the open, before its feet where there is a choice.)
        let away = |t: TilePos| by.filter(|b| b.is_hero() || self.who_index(*b).is_some()).map_or_else(|| (t.0 - at.0).abs().max((t.1 - at.1).abs()), |b| self.dist_to(b, t));
        let fits = |t: &TilePos| self.chasm_in_space(*t, n).is_none() && self.space_for(*t, n, fly).is_some_and(|(s, _)| !s.iter().any(|p| taken.contains(p)));
        let spots = (-OUT_WITHIN..=OUT_WITHIN).flat_map(|dy| (-OUT_WITHIN..=OUT_WITHIN).map(move |dx| (at.0 + dx, at.1 + dy))).filter(fits);
        if let Some(t) = spots.min_by_key(|t| (away(*t) == 0, away(*t), -(t.0 + t.1), t.0)) {
            self.put_space(who, t, n);
        }
        if prone && !self.immune_to_condition(who, Condition::Prone) {
            if let Some(l) = self.who_conditions_mut(who) {
                conditions::apply(l, &ConditionSpec::new(Condition::Prone, 0.0));
            }
        }
        let line = match by {
            Some(b) => crate::lang::tr_ui("{} is out of {}").replacen("{}", &self.who_name(who), 1).replacen("{}", &self.who_name(b), 1),
            None => crate::lang::tr_ui("{} is free").replacen("{}", &self.who_name(who), 1),
        };
        self.fight_log(line);
        self.refresh_turn_speed(who);
        // (An AI that had nowhere to walk to may go on with its turn.)
        if let Some(c) = self.fight.as_mut().filter(|c| c.current().who == who) {
            c.turn.ai_walked = false;
        }
        let now = self.who_space(who);
        if prone {
            self.areas_on_way(who, &[was, now], false);
        }
    }

    /// What being swallowed gave `who` is over. False: it was inside nobody.
    fn lets_loose(&mut self, who: Who) -> bool {
        let Some(l) = self.who_conditions_mut(who) else { return false };
        let Some(source) = l.iter().find(|a| matches!(a.buff, Some(Buff::Swallowed { .. }))).map(|a| a.source.clone()) else { return false };
        conditions::remove_source(l, &source);
        l.retain(|a| !matches!(a.buff, Some(Buff::Swallowed { .. })));
        true
    }

    /// Everyone inside `who`, which has just died or been knocked out, is out of it; `who` itself, dead inside another, lies beside that one.
    pub(super) fn opens_up(&mut self, who: Who) {
        for w in self.inside_of(who) {
            self.comes_out(w, true);
        }
        if self.swallowed(who) {
            self.comes_out(who, false);
        }
    }

    /// The fight is over: nobody is inside anybody.
    pub(super) fn nobody_inside(&mut self) {
        let list: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().map(|f| f.who).filter(|w| self.swallowed(*w)).collect());
        for w in list {
            self.comes_out(w, true);
        }
    }

    /// `who` teleported while it was inside a creature: it is out, prone, where the spell took it.
    pub(super) fn teleported_out(&mut self, who: Who) {
        let by = self.swallower(who);
        if !self.lets_loose(who) {
            return;
        }
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &ConditionSpec::new(Condition::Prone, 0.0));
        }
        if let Some(b) = by {
            let line = crate::lang::tr_ui("{} is out of {}").replacen("{}", &self.who_name(who), 1).replacen("{}", &self.who_name(b), 1);
            self.fight_log(line);
        }
        self.refresh_turn_speed(who);
    }

    /// `who`'s turn starts or ends (`end`): the inside of `who` hurts whom it has there, or `who` is hurt inside another
    /// (`Swallow::hurts`); a giant frog gives up its catch then.
    pub(super) fn inside_hurts(&mut self, who: Who, end: bool) {
        let mut due: Vec<(Who, Who)> = Vec::new();
        if let Some(s) = self.swallows(who) {
            if s.hurts == (if end { SwallowHurts::OwnEnd } else { SwallowHurts::OwnStart }) {
                // (A giant frog's acid comes on its next turn, not on the one it swallowed.)
                let fresh = self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| f.mon.gulped.clone()).unwrap_or_default();
                due.extend(self.inside_of(who).into_iter().filter(|w| !(s.once && fresh.contains(w))).map(|w| (who, w)));
            }
        }
        if !end {
            due.extend(self.swallower(who).filter(|b| self.swallows(*b).is_some_and(|s| s.hurts == SwallowHurts::TargetStart)).map(|b| (b, who)));
        }
        for (by, w) in due {
            let Some(s) = self.swallows(by) else { continue };
            // (One before it may have ended the fight.)
            if !self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| !f.out) {
                continue;
            }
            let parts: Vec<_> = s.damage.iter().map(|o| (super::roll_damage(&o.dice, false), o.damage_type)).collect();
            if !parts.is_empty() {
                let line = crate::lang::tr_ui("{}: inside {}").replacen("{}", &self.who_name(w), 1).replacen("{}", &self.who_name(by), 1);
                self.damage_said_of(format!("{line} "), w, &parts, Some(by), crate::srd::HitKind::Plain);
            }
            if s.once && self.swallower(w) == Some(by) {
                self.comes_out(w, true);
            }
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)).filter(|_| end) {
            f.mon.gulped.clear();
        }
    }

    /// `by`, inside `target`, dealt it `n` damage: counted for this turn.
    pub(super) fn hurt_from_inside(&mut self, target: Who, by: Who, n: i32) {
        if n <= 0 || self.swallower(by) != Some(target) {
            return;
        }
        let Some(m) = self.fight.as_mut().and_then(|c| c.fighter_mut(target)).map(|f| &mut f.mon) else { return };
        match m.from_inside.iter_mut().find(|x| x.0 == by) {
            Some(x) => x.1 += n,
            None => m.from_inside.push((by, n)),
        }
    }

    /// A turn is over: whoever took enough damage in it from one inside it saves or throws up all it has there (`Swallow::throws_up_at`).
    pub(super) fn throws_up(&mut self) {
        let hurt: Vec<(Who, i32)> = self.fight.as_mut().map_or(Vec::new(), |c| c.order.iter_mut().map(|f| (f.who, std::mem::take(&mut f.mon.from_inside), f.out)).filter(|x| !x.2).filter_map(|x| Some((x.0, x.1.iter().map(|y| y.1).max()?))).collect());
        for (who, most) in hurt {
            let Some(s) = self.swallows(who).filter(|s| s.throws_up_at > 0 && most >= s.throws_up_at as i32) else { continue };
            let inside = self.inside_of(who);
            if inside.is_empty() {
                continue;
            }
            let rec = self.who_check(who, "con", s.save_dc, true);
            let line = format!("{}: {}", self.who_name(who), Self::save_said(crate::srd::Ability::Con, rec.as_ref(), s.save_dc));
            self.fight_log(line);
            if rec.is_some_and(|r| r.success == Some(true)) {
                continue;
            }
            let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui("throws up whom it swallowed"));
            self.fight_log(line);
            for w in inside {
                self.comes_out(w, true);
            }
        }
    }

    /// Whoever is gone while an action of its holds somebody (`StatAction::vanishes`) is out of the world as long as it does, and back
    /// when it no longer does (`back_in_the_world` finds it a place).
    pub(super) fn settle_vanished(&mut self) {
        let Some(c) = &self.fight else { return };
        let can: Vec<(Who, Vec<StatAction>)> = c.order.iter().filter(|f| !f.out).filter_map(|f| self.vanishing(f.who).map(|a| (f.who, a))).collect();
        for (who, acts) in can {
            let holds = |w: Who, up: bool| up && w != who && acts.iter().any(|a| self.under_action(who, a, w));
            let held = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| holds(f.who, !f.out && !f.down)));
            let gone = self.who_conditions(who).iter().any(|a| a.source == VANISHED);
            if held == gone {
                continue;
            }
            let Some(l) = self.who_conditions_mut(who) else { continue };
            if held {
                conditions::apply_buff(l, Buff::Apart, 0.0, VANISHED);
            } else {
                conditions::remove_source(l, VANISHED);
            }
            let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui(if held { "disappears" } else { "is back" }));
            self.fight_log(line);
        }
    }

    /// The actions of `who` during which it is gone; none for most.
    fn vanishing(&self, who: Who) -> Option<Vec<StatAction>> {
        let b = self.who_block(who)?;
        let v: Vec<StatAction> = b.actions.iter().filter(|a| a.vanishes).cloned().collect();
        (!v.is_empty()).then_some(v)
    }
}
