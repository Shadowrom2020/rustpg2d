//! The fight AI's spells (characters with a class, monsters with a stat block's spellcasting):
//! which spell to cast, at whom, at which slot. Healing a badly hurt ally first (walking up to one that is down when no healing
//! reaches it from here), else making one that is down stable, then an area that
//! catches two foes or more and no ally, then a condition that takes the strongest foe out of the fight (not while
//! concentrating), then single-target damage (a slot only when the target can take it).

use super::casting::CastAt;
use super::{Side, Who};
use crate::grid::TilePos;
use crate::runtime::Game;
use crate::skills::{SpellPart, SpellRange};
use crate::srd::combat::{space_anchor, space_dist};
use crate::srd::conditions::Buff;
use crate::srd::MultiUse;

/// What a candidate cast does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum CastKind {
    Heal,
    /// An ally at 0 hit points made stable (Spare the Dying).
    Stabilize,
    Area,
    Condition,
    Damage,
}

/// A spell the AI could cast now at a target.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct Cand {
    pub spell: String,
    pub slot: u32,
    pub kind: CastKind,
    /// The average damage (or healing) at this slot; a condition's strength (`control_weight`).
    pub avg: i32,
    /// Foes / allies an area catches (single targets: 1 / 0).
    pub foes: usize,
    pub allies: usize,
    /// The target's hit points left (damage).
    pub target_hp: i32,
    /// It needs concentration and the caster already concentrates.
    pub blocked: bool,
    /// The mode it is cast in (`SpellPart::Mode`: a Command's word).
    pub mode: usize,
}

/// Which candidate to cast (an index), by the AI's rules.
pub(in crate::runtime) fn pick_cast(cands: &[Cand]) -> Option<usize> {
    let ok = |c: &Cand| !c.blocked;
    let best = |kind: CastKind, f: &dyn Fn(&Cand) -> bool| {
        // (The strongest; among equals the lowest slot.)
        cands.iter().enumerate().filter(|(_, c)| c.kind == kind && ok(c) && f(c)).max_by_key(|(_, c)| (c.avg, -(c.slot as i32))).map(|(k, _)| k)
    };
    // (One that is down gets up with any hit point: the cheapest slot, the strongest of those.)
    if let Some((k, _)) = cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Heal && ok(c) && c.target_hp <= 0).min_by_key(|(_, c)| (c.slot, -c.avg)) {
        return Some(k);
    }
    if let Some(k) = best(CastKind::Heal, &|_| true) {
        // (The strongest heal, cast at its lowest slot.)
        let spell = &cands[k].spell;
        return cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Heal && &c.spell == spell).min_by_key(|(_, c)| c.slot).map(|(k, _)| k);
    }
    if let Some(k) = best(CastKind::Stabilize, &|_| true) {
        return Some(k);
    }
    if let Some(k) = cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Area && ok(c) && c.foes >= 2 && c.allies == 0).max_by_key(|(_, c)| (c.foes as i32 * c.avg, -(c.slot as i32))).map(|(k, _)| k) {
        return Some(k);
    }
    // A condition that takes a foe out of the fight (its strength in `avg`, see `control_weight`),
    // the strongest at its lowest slot; a weak one (prone…) isn't worth the action.
    if let Some(k) = cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Condition && ok(c) && c.avg >= 2).max_by_key(|(_, c)| (c.avg, -(c.slot as i32))).map(|(k, _)| k) {
        return Some(k);
    }
    // Damage: the best cantrip, unless the target can take twice that: then a slot (the lowest
    // one of the strongest such spell).
    let cantrip = best(CastKind::Damage, &|c| c.slot == 0);
    let tough = cantrip.is_none_or(|k| cands.iter().any(|c| c.kind == CastKind::Damage && c.target_hp >= 2 * cands[k].avg));
    if tough {
        if let Some(k) = cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Damage && ok(c) && c.slot > 0).max_by_key(|(_, c)| (c.avg, -(c.slot as i32))).map(|(k, _)| k) {
            let spell = &cands[k].spell;
            return cands.iter().enumerate().filter(|(_, c)| c.kind == CastKind::Damage && &c.spell == spell && ok(c)).min_by_key(|(_, c)| c.slot).map(|(k, _)| k);
        }
    }
    cantrip
}

/// How much a condition takes a foe out of the fight: 3 = it can't act (paralyzed, stunned…),
/// 2 = it fights badly (restrained, blinded, frightened…), 1 = hardly (prone, poisoned…).
pub(super) fn control_weight(c: crate::srd::Condition) -> i32 {
    use crate::srd::Condition::*;
    match c {
        Paralyzed | Stunned | Unconscious | Petrified | Incapacitated => 3,
        Restrained | Blinded | Frightened | Charmed => 2,
        _ => 1,
    }
}

/// The average of a dice expression ("2d6+3" → 10).
pub(super) fn average(dice: &str) -> i32 {
    crate::srd::Expr::parse(dice).map_or(0, |e| {
        let (lo, hi) = e.range(&crate::srd::dice::NoMods);
        ((lo + hi) / 2) as i32
    })
}

impl Game {
    /// Whether `w` lies at 0 hit points and makes death saves: not stable, nor a troll that will get up again.
    fn dying(&self, w: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| f.down && !f.out && !f.saves.stable && !f.mon.regen_down)
    }

    /// An ally at 0 hit points that a spell of `me`'s can help, but not with its action from where it stands: healed with a bonus action's
    /// spell at once (Healing Word), else walked to, as far as the spell's range asks for (Cure Wounds' touch), when a tile there is in
    /// this turn's reach. Healing before making it stable (Spare the Dying), the shortest walk first; the spell itself is
    /// [`Self::ai_cast_step`]'s. True when it did something.
    pub(super) fn ai_rescue_step(&mut self, me: Who, side: Side) -> bool {
        let Some(c) = &self.fight else { return false };
        let turn = c.turn.clone();
        let down: Vec<Who> = c.order.iter().filter(|f| f.side == side && f.who != me && f.down && !f.out && !f.mon.regen_down).map(|f| f.who).collect();
        if down.is_empty() {
            return false;
        }
        let concentrating = self.concentration_of(me).is_some();
        // The spells that help one who is down: their range in tiles, whether they heal.
        let mut helps: Vec<(String, u32, crate::skills::SpellDef, i32, bool)> = Vec::new();
        for (id, slot) in self.cast_options(me) {
            let Some(d) = self.project.db.spell(&id).map(|d| d.in_mode(0).at_slot(slot)).filter(|d| slot > 0 || d.level == 0) else { continue };
            let open = match self.cast_time(me, &d) {
                crate::skills::SpellCast::Action => !turn.action && turn.can_use(MultiUse::Spell(&id)),
                crate::skills::SpellCast::Bonus => !turn.bonus,
                _ => false,
            };
            let heals = d.heals();
            if open && (heals || d.parts.contains(&SpellPart::Stabilize)) && !d.self_only() && !(d.concentration && concentrating) {
                let range = self.spell_reach(me, &d).max(1);
                helps.push((id, slot, d, range, heals));
            }
        }
        helps.sort_by_key(|h| (!h.4, h.1));
        let wants = |g: &Game, h: &(String, u32, crate::skills::SpellDef, i32, bool), w: Who| g.may_aim_at(me, &h.2, w) && if h.4 { g.gains_from(&h.2, h.1, w) && !g.cant_regain_hp(w) } else { g.dying(w) };
        // Where it could go first (a walk a turn), and how far that is from somebody.
        let reach = if turn.ai_walked { Default::default() } else { self.reachable(me) };
        let (here, n) = (self.who_tile(me), self.space_n(me));
        let from = |g: &Game, t: TilePos, w: Who| space_dist(space_anchor(t, n), n, g.space_anchor(w), g.space_n(w));
        // The best help this turn: healing before making it stable, the cheapest slot (any hit point brings it up), from here before
        // after a walk, the shortest one: Cure Wounds a few steps on rather than Aid's higher slot at once.
        type Rank = (bool, u32, bool, u32);
        let mut best: Option<(Rank, usize, Who, TilePos)> = None;
        for (k, h) in helps.iter().enumerate() {
            for w in down.iter().copied().filter(|w| wants(self, h, *w)) {
                let now = (self.who_dist(me, w) <= h.3).then_some((0, here));
                let walk = || reach.iter().map(|(t, (cost, _))| (*cost, *t)).filter(|(_, t)| *t != here && from(self, *t, w) <= h.3 && self.cover_from(*t, me, w) != crate::srd::combat::Cover::Total).min();
                let Some((cost, t)) = now.or_else(walk) else { continue };
                let rank = (!h.4, h.1, now.is_none(), cost);
                if best.as_ref().is_none_or(|b| (rank, t) < (b.0, b.3)) {
                    best = Some((rank, k, w, t));
                }
            }
        }
        let Some((rank, k, w, goal)) = best else { return false };
        if !rank.2 {
            let h = &helps[k];
            if self.cast_time(me, &h.2) == crate::skills::SpellCast::Action {
                // (From here with its action: the casting step's.)
                return false;
            }
            let keep = std::mem::take(&mut self.resolving.mode);
            let cast = self.cast_spell_in_fight(&h.0, h.1, CastAt::On(w), false).is_ok();
            self.resolving.mode = keep;
            return cast;
        }
        let path = Self::path_to(&reach, here, goal);
        if path.is_empty() {
            return false;
        }
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
        }
        self.walk(path);
        true
    }

    /// The mode of a spell that gives disadvantage on one ability's checks (Hex) worth most against `target`: Dexterity on one that is
    /// hidden or sneaks better than it is strong, Strength or Dexterity (the better of the two: its way out of a grip) else.
    pub(super) fn ai_hexed_ability(&self, d: &crate::skills::SpellDef, target: Who) -> Option<usize> {
        use crate::srd::Ability;
        let of = |k: usize| d.in_mode(k).parts.iter().find_map(|p| if let SpellPart::Buff { buff: Buff::Disadvantage { checks: true, ability: Some(a), .. }, .. } = p { Some(*a) } else { None });
        of(0)?;
        let hides = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.hidden);
        let want = if hides || self.who_mod(target, Ability::Dex) > self.who_mod(target, Ability::Str) { Ability::Dex } else { Ability::Str };
        Some((0..d.modes().len()).find(|k| of(*k) == Some(want)).unwrap_or(0))
    }

    /// The AI's spells that help its side, or mark whom it is about to fight (true = cast), each at its lowest slot:
    /// - **Bless** (a die on attack rolls) in the first two rounds, nobody of its side badly hurt, when two of them or more would have it;
    /// - **Sanctuary** (a bonus action) on an ally that lies dying or is below a third of its hit points, with a foe next to it;
    /// - **Invisibility** on itself or an ally it touches, below a third of its hit points with a foe next to it, when it has no healing;
    /// - **Hex** and the like (a bonus action: more damage against the marked one) on the nearest foe, and on another once that one is down.
    ///
    /// None that needs concentration while it concentrates.
    pub(super) fn ai_boon_step(&mut self, me: Who, side: Side) -> bool {
        let Some(c) = &self.fight else { return false };
        let (turn, round) = (c.turn.clone(), c.round);
        if turn.action && turn.bonus {
            return false;
        }
        let up = |f: &&super::Fighter| !f.out && !f.down;
        let allies: Vec<Who> = c.order.iter().filter(|f| f.side == side && !f.out).map(|f| f.who).collect();
        let foes: Vec<Who> = c.order.iter().filter(|f| f.side != side).filter(up).map(|f| f.who).collect();
        let concentrating = self.concentration_of(me).is_some();
        let low = |g: &Self, w: Who| {
            let (hp, max) = g.who_hp(w);
            hp > 0 && hp * 3 < max
        };
        let pressed = |g: &Self, w: Who| foes.iter().any(|f| g.who_dist(*f, w) <= 1 && crate::srd::conditions::can_act(g.who_conditions(*f)));
        let mut options: Vec<(String, u32)> = self.cast_options(me).into_iter().filter(|(id, slot)| *slot > 0 || self.project.db.spell(id).is_some_and(|d| d.level == 0 || d.moves_when_down())).collect();
        options.retain(|(id, _)| turn.can_use(MultiUse::Spell(id)));
        options.sort_by_key(|o| o.1);
        let heals = options.iter().any(|(id, _)| self.project.db.spell(id).is_some_and(|d| d.heals()));
        for (id, slot) in options {
            let Some(whole) = self.project.db.spell(&id).cloned() else { continue };
            let d = whole.in_mode(0).at_slot(slot);
            let open = match self.cast_time(me, &d) {
                crate::skills::SpellCast::Action => !turn.action,
                crate::skills::SpellCast::Bonus => !turn.bonus,
                _ => false,
            };
            // (Hex goes over to another once its creature is down: it is concentrated on already.)
            let over = slot == 0 && whole.moves_when_down();
            if !open || d.area.is_some() || (d.concentration && concentrating && !over) {
                continue;
            }
            let gives = |f: &dyn Fn(&Buff) -> bool| d.parts.iter().any(|p| matches!(p, SpellPart::Buff { buff, .. } | SpellPart::Mark { buff } if f(buff)));
            let mine = format!("{id}@");
            let has = |g: &Self, w: Who| g.who_conditions(w).iter().any(|a| a.source.starts_with(&mine));
            let range = if d.self_only() { 0 } else { self.spell_reach(me, &d).max(1) };
            let takes = |g: &Self, w: Who| (w == me || g.who_dist(me, w) <= range) && !has(g, w) && g.may_aim_at(me, &d, w) && g.cover(me, w) != crate::srd::combat::Cover::Total;
            let (mut on, mut mode) = (None, 0);
            if gives(&|b| matches!(b, Buff::AttackDie { minus: false, .. })) {
                let well = |g: &Self| allies.iter().all(|w| g.who_hp(*w).0 > 0 && !low(g, *w));
                if round <= 2 && !turn.attacked && well(self) && allies.iter().filter(|w| takes(self, **w)).count() >= 2 {
                    on = allies.iter().copied().filter(|w| takes(self, *w)).max_by_key(|w| self.who_hp(*w).1);
                }
            } else if gives(&|b| matches!(b, Buff::Sanctuary { .. })) {
                on = allies.iter().copied().filter(|w| *w != me && takes(self, *w) && (self.dying(*w) || low(self, *w)) && pressed(self, *w)).min_by_key(|w| self.who_hp(*w).0);
            } else if d.parts.iter().any(|p| matches!(p, SpellPart::Condition { condition: crate::srd::Condition::Invisible, on_fail: false, .. })) {
                let seen = |g: &Self, w: Who| !crate::srd::conditions::has(g.who_conditions(w), crate::srd::Condition::Invisible);
                if !heals && !turn.attacked {
                    on = allies.iter().copied().filter(|w| takes(self, *w) && low(self, *w) && seen(self, *w) && pressed(self, *w)).min_by_key(|w| (*w != me, self.who_hp(*w).0));
                }
            } else if self.cast_time(me, &d) == crate::skills::SpellCast::Bonus && d.parts.iter().any(|p| matches!(p, SpellPart::Mark { buff: Buff::HitDamage { .. } })) {
                on = foes.iter().copied().filter(|w| takes(self, *w) && self.can_see(me, *w)).min_by_key(|w| (self.who_dist(me, *w), self.who_hp(*w).0));
                mode = on.map_or(0, |w| self.ai_mode(me, &whole, w));
            }
            let Some(w) = on else { continue };
            let keep = std::mem::replace(&mut self.resolving.mode, mode);
            let cast = self.cast_spell_in_fight(&id, slot, CastAt::On(w), false).is_ok();
            self.resolving.mode = keep;
            if cast {
                return true;
            }
        }
        false
    }

    /// The AI's spell this step, cast if one fits (true = cast).
    pub(super) fn ai_cast_step(&mut self, me: Who, side: Side) -> bool {
        let Some(c) = &self.fight else { return false };
        // (Its action, or a spell its Multiattack names in an attack's place: a dragon's Scorching Ray.)
        let turn = c.turn.clone();
        if turn.action && !turn.multi.iter().any(|p| !p.spells.is_empty()) {
            return false;
        }
        let mut options = self.cast_options(me);
        options.retain(|(id, _)| turn.can_use(MultiUse::Spell(id)));
        if options.is_empty() {
            return false;
        }
        let order: Vec<(Who, Side, bool)> = c.order.iter().filter(|f| !f.out).map(|f| (f.who, f.side, f.down)).collect();
        let concentrating = self.concentration_of(me).is_some();
        let mut cands: Vec<(Cand, CastAt)> = Vec::new();
        for (id, slot) in options {
            // (A spell with modes: the computer's casters take the first.)
            let Some(d) = self.project.db.spell(&id).map(|d| d.in_mode(0)) else { continue };
            // (Used again without a slot: by its own action, `SpellPart::Again`.)
            let again = slot == 0 && d.level > 0;
            let casting = if again { d.again().map_or(d.casting, |a| a.0) } else { self.cast_time(me, &d) };
            // (Divine Aid: with the bonus action, beside what else it does.)
            let aid = !again && casting == crate::skills::SpellCast::Bonus && d.casting != casting && !turn.bonus;
            if (casting != crate::skills::SpellCast::Action && !aid) || (!again && d.again().is_some_and(|a| !a.1)) {
                continue;
            }
            let d = d.at_slot(if again { self.again_slot(me, &id).unwrap_or(slot) } else { slot });
            let d = match (again, d.again()) {
                (true, Some((_, _, feet))) if feet > 0 => crate::skills::SpellDef { range: SpellRange::Feet(feet), ..d },
                _ => d,
            };
            let lvl = self.scale_level(me, &d, slot);
            let avg_of = |g: &Game, p: &[(u32, String)]| crate::skills::dice_at(p, lvl).map_or(0, |x| average(&g.spell_dice(me, x)));
            let damage = d.parts.iter().find_map(|p| if let SpellPart::Damage { by_level, .. } = p { Some(avg_of(self, by_level)) } else { None });
            // (Aid's higher maximum brings as many hit points: enough to get up on.)
            let heal = d.parts.iter().find_map(|p| if let SpellPart::Heal { by_level, .. } | SpellPart::RaiseMaxHp { by_level } = p { Some(avg_of(self, by_level)) } else { None });
            let condition = d.parts.iter().find_map(|p| if let SpellPart::Condition { condition, on_fail: true, .. } = p { Some(*condition) } else { None });
            let blocked = d.concentration && concentrating && !again;
            let range = if d.self_only() { 0 } else { self.spell_reach(me, &d).max(1) };
            let in_range = |g: &Game, w: Who| g.who_dist(me, w) <= range.max(1);
            let base = Cand { spell: id.clone(), slot, kind: CastKind::Damage, avg: 0, foes: 1, allies: 0, target_hp: 0, blocked, mode: 0 };
            if let (Some(h), true) = (heal, d.heals()) {
                // The most hurt ally in range that is down or below a third of its hit points.
                // (A higher maximum counts once: not for one who has it already.)
                let once = d.parts.iter().any(|p| matches!(p, SpellPart::RaiseMaxHp { .. }));
                let has = |w: Who| once && self.who_conditions(w).iter().any(|a| a.source.starts_with(&format!("{id}@")));
                let hurt = order.iter().filter(|(w, s, _)| *s == side && in_range(self, *w) && !has(*w) && self.may_aim_at(me, &d, *w)).filter(|(w, _, down)| {
                    let (hp, max) = self.who_hp(*w);
                    *down || (max > 0 && hp * 3 < max)
                });
                if let Some((w, _, _)) = hurt.min_by_key(|(w, _, _)| self.who_hp(*w).0) {
                    cands.push((Cand { kind: CastKind::Heal, avg: h, target_hp: self.who_hp(*w).0, ..base.clone() }, CastAt::On(*w)));
                }
                continue;
            }
            if d.parts.contains(&SpellPart::Stabilize) {
                if let Some((w, _, _)) = order.iter().filter(|(w, s, _)| *s == side && in_range(self, *w) && self.dying(*w) && self.may_aim_at(me, &d, *w)).min_by_key(|(w, _, _)| self.who_dist(me, *w)) {
                    cands.push((Cand { kind: CastKind::Stabilize, ..base.clone() }, CastAt::On(*w)));
                }
                continue;
            }
            // (A picture of something, a zone whoever is in it may let act on them: nothing it could judge by whom it catches.)
            let picture = |p: &SpellPart| matches!(p, SpellPart::Willing) || matches!(p, SpellPart::Lasting { effect } if !effect.prop.is_empty());
            if !d.offensive() && d.parts.iter().any(picture) {
                continue;
            }
            // (An area, or a wall that acts on whom it stands on.)
            let spread = d.area.is_some() || d.wall_acts().is_some();
            // (Foes it sees, with a line to them: not behind total cover.)
            let foes: Vec<Who> = order
                .iter()
                .filter(|(w, s, down)| *s != side && !*down && self.can_see(me, *w) && self.who_dist(me, *w) <= range.max(1) + if spread { 4 } else { 0 } && self.cover(me, *w) != crate::srd::combat::Cover::Total)
                .map(|x| x.0)
                .collect();
            if foes.is_empty() {
                continue;
            }
            if spread {
                // The point that catches the most foes and none of its own side.
                let mut best: Option<(Cand, CastAt)> = None;
                // (Moonbeam moved: it burns whom it comes over, not those already in it.)
                let moved = (again && d.steered().is_some()).then(|| self.spell_source(me, &d));
                for at in foes.iter().map(|f| CastAt::Tile(self.who_tile(*f))).chain(self.line_aims(me, &d)) {
                    let Ok((mut hit, to)) = self.spell_targets(me, &d, slot, at) else { continue };
                    if let Some(source) = &moved {
                        hit.retain(|w| !self.in_area_of(source, *w));
                        if self.can_steer(source, to).is_err() || !hit.iter().any(|w| foes.contains(w)) {
                            continue;
                        }
                    }
                    hit.retain(|w| foes.contains(w) || order.iter().any(|(o, s, _)| o == w && *s == side));
                    let nf = hit.iter().filter(|w| order.iter().any(|(o, s, _)| o == *w && *s != side)).count();
                    let na = hit.iter().filter(|w| order.iter().any(|(o, s, _)| o == *w && *s == side)).count();
                    if best.as_ref().is_none_or(|b| nf > b.0.foes || (nf == b.0.foes && na < b.0.allies)) {
                        best = Some((Cand { kind: CastKind::Area, avg: damage.unwrap_or(0), foes: nf, allies: na, ..base.clone() }, at));
                    }
                }
                cands.extend(best);
                continue;
            }
            // (Used again, Arcane Hand: where it goes needn't be seen.)
            let unseen = |w: Who| !(again && d.parts.contains(&SpellPart::PlaceInSight { cast_only: true })) && self.place_unseen(me, &d, CastAt::On(w));
            // (A spell for some creature types alone: Animal Friendship's beasts.)
            let targets: Vec<Who> = foes.into_iter().filter(|w| in_range(self, *w) && d.allows_type(&self.who_kind(*w)) && !unseen(*w)).collect();
            // (Command: a foe's whole turn, the strongest one's that wasn't told anything yet.)
            let told = |b: &crate::srd::conditions::Buff| matches!(b, crate::srd::conditions::Buff::Commanded { .. });
            if d.parts.iter().any(|p| matches!(p, SpellPart::Buff { buff, .. } if told(buff))) {
                let whole = self.project.db.spell(&id).cloned().unwrap_or_else(|| d.clone());
                if let Some(t) = targets.iter().copied().filter(|w| !crate::srd::conditions::buffs(self.who_conditions(*w)).any(told) && crate::srd::conditions::can_act(self.who_conditions(*w))).max_by_key(|w| self.who_hp(*w).1) {
                    cands.push((Cand { kind: CastKind::Condition, avg: 2, mode: self.ai_mode(me, &whole, t), ..base.clone() }, CastAt::On(t)));
                }
                continue;
            }
            // (Maze, Resilient Sphere: the strongest foe out of the fight; Phantasmal Force: what it does each turn.)
            let away = |p: &SpellPart| matches!(p, SpellPart::Buff { buff: crate::srd::conditions::Buff::Apart, .. });
            let gnaws = d.parts.iter().find_map(|p| if let SpellPart::Repeat { damage: true, by_level, .. } = p { (!by_level.is_empty()).then(|| avg_of(self, by_level)) } else { None });
            if condition.is_none() && damage.is_none() && (d.parts.iter().any(away) || gnaws.is_some()) {
                let has = |w: Who| self.who_conditions(w).iter().any(|a| a.source.starts_with(&format!("{id}@")));
                if let Some(t) = targets.iter().copied().filter(|w| !has(*w)).max_by_key(|w| self.who_hp(*w).1) {
                    cands.push((Cand { kind: CastKind::Condition, avg: if gnaws.is_some() { 2 } else { 3 }, ..base.clone() }, CastAt::On(t)));
                }
                continue;
            }
            if let (Some(cond), None) = (condition, damage) {
                // The strongest foe in range without the condition yet.
                if let Some(t) = targets.iter().copied().filter(|w| !crate::srd::conditions::has(self.who_conditions(*w), cond)).max_by_key(|w| self.who_hp(*w).1) {
                    cands.push((Cand { kind: CastKind::Condition, avg: control_weight(cond), ..base.clone() }, CastAt::On(t)));
                }
                continue;
            }
            if let Some(avg) = damage {
                // The most hurt foe in range (to finish it), else the nearest.
                if let Some(t) = targets.iter().copied().min_by_key(|w| (self.who_hp(*w).0, self.who_dist(me, *w))) {
                    cands.push((Cand { kind: CastKind::Damage, avg, target_hp: self.who_hp(t).0, ..base.clone() }, CastAt::On(t)));
                }
            }
        }
        // (Damage at will only where it is worth the attacks it takes the place of, or nobody can be attacked.)
        if !turn.multi.is_empty() && cands.iter().any(|c| c.0.kind == CastKind::Damage) {
            let hits = self.ai_can_hit(me, side);
            let b = self.who_block(me);
            let at_will = |id: &str| b.as_ref().and_then(|b| b.spellcasting.as_ref()).is_some_and(|s| s.spells.iter().any(|x| x.spell == id && x.per_day == 0 && (x.innate || x.level == 0)));
            cands.retain(|(c, _)| c.kind != CastKind::Damage || !hits || !at_will(&c.spell) || self.worth_the_place(me, MultiUse::Spell(&c.spell), c.avg));
        }
        let list: Vec<Cand> = cands.iter().map(|c| c.0.clone()).collect();
        let Some(k) = pick_cast(&list) else { return false };
        let (cand, at) = cands.swap_remove(k);
        // (In its first mode, a Command's word as it serves; a mode the hero chose for the spell opening the fight is kept for the hero's turn.)
        let keep = std::mem::replace(&mut self.resolving.mode, cand.mode);
        if let Some(c) = &mut self.fight {
            c.turn.action = false;
        }
        let cast = self.cast_spell_in_fight(&cand.spell, cand.slot, at, false).is_ok();
        self.resolving.mode = keep;
        if let Some(c) = &mut self.fight {
            c.turn.action = turn.action;
            if cast {
                c.turn.used(MultiUse::Spell(&cand.spell));
            }
        }
        cast
    }

    /// A teleport by the AI's own judgement (Misty Step, Teleport in a fight: `SpellDef::hops`), cast if it fits
    /// (true = cast): badly hurt (below half its hit points) with a foe next to it, as far from its foes as the
    /// spell reaches; else, with a teleport of a bonus action and no foe it can attack from here, next to the
    /// nearest foe (a melee fighter) or a few squares from it (a shooter). One teleport a turn.
    pub(super) fn ai_hop_step(&mut self, me: Who, side: Side) -> bool {
        let Some(c) = &self.fight else { return false };
        let turn = c.turn.clone();
        if turn.hopped {
            return false;
        }
        let foes: Vec<Who> = c.order.iter().filter(|f| f.side != side && !f.out && !f.down).map(|f| f.who).collect();
        if foes.is_empty() {
            return false;
        }
        let (hp, max) = self.who_hp(me);
        let pressed = foes.iter().any(|f| self.who_dist(me, *f) <= 1 && crate::srd::conditions::can_act(self.who_conditions(*f)));
        // (Inside a creature: out of it, whatever its hit points.)
        let flee = (pressed && max > 0 && hp * 2 < max) || self.swallowed(me);
        let specs = self.attack_specs(me);
        let reaches = foes.iter().any(|f| specs.iter().any(|s| self.can_attack(me, *f, s).is_ok()));
        let melee = specs.iter().any(|s| !s.ranged);
        for (id, slot) in self.cast_options(me) {
            let Some(d) = self.project.db.spell(&id).map(|d| d.in_mode(0)) else { continue };
            if !d.hops() || d.level > 0 && slot == 0 {
                continue;
            }
            let ready = match d.casting {
                crate::skills::SpellCast::Action => !turn.action,
                crate::skills::SpellCast::Bonus => !turn.bonus,
                _ => false,
            };
            // (Toward a foe only with a bonus action: the action is still there for the blow.)
            let toward = !flee && !reaches && d.casting == crate::skills::SpellCast::Bonus;
            if !ready || !(flee || toward) {
                continue;
            }
            let mut tiles = self.hop_tiles(me, &d);
            if tiles.is_empty() && d.hops_anywhere() {
                // (Anywhere on the map: the squares within 12 of it are plenty to choose from.)
                let here = self.who_tile(me);
                tiles = (here.1 - 12..=here.1 + 12).flat_map(|y| (here.0 - 12..=here.0 + 12).map(move |x| (x, y))).filter(|t| self.hop_free(*t)).collect();
            }
            let near = |g: &Game, t: crate::grid::TilePos| foes.iter().map(|f| g.who_space(*f).into_iter().map(|p| p.0.abs_diff(t.0).max(p.1.abs_diff(t.1)) as i32).min().unwrap_or(99)).min().unwrap_or(99);
            let want = if melee { 1 } else { 4 };
            let best = if flee { tiles.into_iter().max_by_key(|t| near(self, *t)) } else { tiles.into_iter().min_by_key(|t| (near(self, *t) - want).abs()) };
            let Some(t) = best else { continue };
            if !flee && near(self, t) >= near(self, self.who_tile(me)) {
                continue;
            }
            let keep = std::mem::take(&mut self.resolving.mode);
            let cast = self.cast_spell_in_fight(&id, slot, CastAt::Tile(t), false).is_ok();
            self.resolving.mode = keep;
            if cast {
                if let Some(c) = &mut self.fight {
                    c.turn.hopped = true;
                }
                return true;
            }
        }
        false
    }

    /// Whether `who` has the goblin's *Nimble Escape* (Disengage or Hide as a bonus action).
    pub(super) fn nimble(&self, who: Who) -> bool {
        self.who_block(who).is_some_and(|b| b.features.iter().any(|f| f.name.eq_ignore_ascii_case("Nimble Escape")))
    }

    /// Shove or grapple instead of attacking `target` when it pays (true = done, the action
    /// spent): a shove prone when an ally of its side is next to the target too (their melee
    /// attacks get advantage); a grapple on a caster or a shooter, with a free hand. Only when its
    /// Athletics is at least the target's better Athletics or Acrobatics, the target small enough,
    /// once per target and round.
    pub(super) fn ai_wrestle(&mut self, me: Who, side: Side, target: Who) -> bool {
        let Some(c) = &self.fight else { return false };
        let round = c.round;
        let named = !c.turn.multi.is_empty();
        if c.ai_wrestled.contains(&(target, round)) || !crate::srd::combat::can_grapple(self.who_size(me), self.who_size(target)) {
            return false;
        }
        // (Only when the target's better STR or DEX save fails the DC on 10 or less: at least even odds.)
        let theirs = self.save_bonus(target, "str").max(self.save_bonus(target, "dex"));
        if (self.unarmed_dc(me) as i64) < 11 + theirs {
            return false;
        }
        let conds = self.who_conditions(target);
        let ally_next = c.order.iter().any(|a| a.side == side && a.who != me && !a.out && !a.down && self.who_dist(a.who, target) <= 1);
        let free_hand = self.worn(me, crate::defs::EquipSlot::Offhand).is_none();
        let caster_or_shooter = !self.cast_options(target).is_empty() || self.attack_specs(target).iter().all(|s| s.ranged);
        // (Its bite needs a held target and no attack of its own grapples: it takes hold with its hands.)
        let grips = |s: &super::AttackSpec| s.riders.iter().any(|r| r.condition == Some(crate::srd::Condition::Grappled));
        let must_hold = self.ai_needs_hold(me) && !self.attack_specs(me).iter().any(grips);
        let holdable = free_hand && !crate::srd::conditions::has(conds, crate::srd::Condition::Grappled) && c.fighter(me).is_some_and(|f| f.grappling.is_none());
        let aim = if must_hold && holdable {
            super::Aim::Grapple
        } else if named {
            // (It would take the whole Multiattack.)
            return false;
        } else if ally_next && !crate::srd::conditions::has(conds, crate::srd::Condition::Prone) {
            super::Aim::Shove
        } else if holdable && caster_or_shooter {
            super::Aim::Grapple
        } else {
            return false;
        };
        if let Some(c) = &mut self.fight {
            c.ai_wrestled.push((target, round));
            c.shove_push = false;
        }
        self.act_on(&aim, target).is_ok()
    }

    /// Nimble Escape's or a class's (Cunning Action) Hide as the bonus action, when it is out of plain sight (obscured or behind
    /// three-quarters cover from every foe): Stealth against DC 15 (SRD 5.2.1).
    pub(super) fn ai_hide_bonus(&mut self, me: Who, side: Side) {
        let foes: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| f.side != side && !f.out && !f.down).map(|f| f.who).collect());
        if foes.iter().any(|f| self.sees(*f, me) == super::vision::Sight::Clear && self.cover(*f, me) < crate::srd::combat::Cover::ThreeQuarters) {
            return;
        }
        if self.ai_bonus_basic(me, "hide") {
            return;
        }
        let ok = self.try_hide(me);
        if let Some(c) = &mut self.fight {
            c.turn.bonus = true;
        }
        let name = self.who_name(me);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui(if ok { "hides" } else { "fails to hide" })));
    }

    /// Whether the AI's offensive spells reach `tiles` away (a caster keeps its distance). One it can't cast now because it
    /// concentrates on another doesn't count (a succubus that charmed someone comes near), nor one that takes a minute (Geas).
    pub(super) fn ai_spell_range(&self, who: Who) -> i32 {
        let held = self.concentration_of(who).is_some();
        let now = |d: &crate::skills::SpellDef| matches!(self.cast_time(who, d), crate::skills::SpellCast::Action | crate::skills::SpellCast::Bonus);
        self.cast_options(who).iter().filter_map(|(id, slot)| self.project.db.spell(id).filter(|d| now(d) && !(held && d.concentration && (*slot > 0 || d.level == 0)))).map(|d| d.in_mode(0)).filter(|d| d.offensive() && d.range != SpellRange::Caster).map(|d| d.range.tiles()).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(spell: &str, slot: u32, kind: CastKind, avg: i32) -> Cand {
        Cand { spell: spell.into(), slot, kind, avg, foes: 1, allies: 0, target_hp: 9, blocked: false, mode: 0 }
    }

    #[test]
    fn the_ai_heals_first_then_areas_then_damage() {
        let heal = cand("cure-wounds", 1, CastKind::Heal, 7);
        let heal2 = cand("cure-wounds", 2, CastKind::Heal, 12);
        let bolt = cand("fire-bolt", 0, CastKind::Damage, 5);
        let missile = cand("magic-missile", 1, CastKind::Damage, 10);
        let ball = Cand { foes: 3, ..cand("fireball", 3, CastKind::Area, 28) };
        // A hurt ally: the heal at its lowest slot.
        assert_eq!(pick_cast(&[bolt.clone(), heal2.clone(), heal.clone()]), Some(2));
        // Three foes in a Fireball and no ally: the area.
        assert_eq!(pick_cast(&[bolt.clone(), missile.clone(), ball.clone()]), Some(2));
        // An ally in it: not.
        assert_eq!(pick_cast(&[bolt.clone(), Cand { allies: 1, ..ball.clone() }]), Some(0));
        // A weak target: the cantrip; a tough one (twice the cantrip's damage): the slot.
        assert_eq!(pick_cast(&[bolt.clone(), missile.clone()]), Some(0));
        assert_eq!(pick_cast(&[Cand { target_hp: 30, ..bolt.clone() }, Cand { target_hp: 30, ..missile.clone() }]), Some(1));
        // A strong condition before damage, the strongest first; a weak one (prone) never.
        let hold = cand("hold-person", 2, CastKind::Condition, control_weight(crate::srd::Condition::Paralyzed));
        let command = cand("command", 1, CastKind::Condition, control_weight(crate::srd::Condition::Prone));
        assert_eq!(pick_cast(&[bolt.clone(), command.clone(), hold.clone()]), Some(2));
        assert_eq!(pick_cast(&[bolt.clone(), command]), Some(0));
        // Concentrating already: no new concentration spell.
        assert_eq!(pick_cast(&[Cand { blocked: true, ..hold }, bolt]), Some(1));
    }
}
