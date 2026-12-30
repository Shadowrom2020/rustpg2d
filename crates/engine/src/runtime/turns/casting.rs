//! Casting a spell (SRD 5.2.1) in a fight, and what a spell's parts do to its targets in and out
//! of fights: the action bar's *Cast* entry aims a spell at a slot level (`Aim::Cast`), the
//! targets come from its range, area (templates on the grid) and target count, then each target
//! takes a spell attack or a saving throw and the parts after it (damage, healing, conditions,
//! buffs, light, unlocking, a script). Concentration: one spell at a time, a CON save on damage.

use gfx::prelude::*;

use super::{AttackSpec, Who};
use crate::grid::{feet_spot, feet_tile, TilePos};
use crate::runtime::Game;
use crate::skills::{Shape, SpellDef, SpellPart, SpellRange};
use crate::srd::conditions::{self, Condition, ConditionSpec, LastsUntil};
use crate::srd::combat::Cover;
use crate::srd::{Ability, Mode};

/// Where a spell is aimed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::runtime) enum CastAt {
    On(Who),
    Tile(TilePos),
}

/// A travel spell's reach in a fight when its range is Self or Sight: the whole map.
pub(in crate::runtime) const HOP_ANYWHERE: i32 = 100_000;

/// A spell's duration in seconds (an instantaneous one's effects: a round). In a fight its rounds are counted when its
/// caster's turns begin (`Game::rounds_run`), so one of a round ends as the caster's next turn begins (Shield) and one of a
/// minute after ten rounds.
fn spell_secs(d: &SpellDef) -> f32 {
    d.duration_rounds.max(1) as f32 * conditions::ROUND
}

/// When a save against what is on a creature is made again (`Game::repeat_saves_at`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveWhen {
    TurnEnd,
    TurnStart,
    Hurt,
}

/// Under what a character's record counts that spell `id` can't act on it again before a long rest (Prayer of Healing), among the
/// uses it has spent: a long rest clears them.
fn once_a_rest(id: &str) -> String {
    format!("spell:{id}")
}

impl Game {
    /// The key effects of `who`'s spells carry (`fireball@player`, `bless@130`).
    pub(in crate::runtime) fn spell_source(&self, who: Who, d: &SpellDef) -> String {
        match who.npc() {
            None => format!("{}@player", d.id),
            Some(uid) => format!("{}@{uid}", d.id),
        }
    }

    /// The tiles a spell's area covers when cast by `who` at `point` (`SpellDef::area_tiles`).
    pub(in crate::runtime) fn area_tiles(&self, who: Who, d: &SpellDef, point: TilePos) -> Vec<TilePos> {
        d.area_tiles_from(self.space_anchor(who), self.space_n(who), point)
    }

    /// The range of spell `d` in `who`'s hands: its own, longer from the levels `SpellPart::Reach` names on (Spare the Dying).
    pub(in crate::runtime) fn spell_range(&self, who: Who, d: &SpellDef) -> SpellRange {
        let Some(by) = d.parts.iter().find_map(|p| if let SpellPart::Reach { by_level } = p { Some(by_level) } else { None }) else { return d.range };
        let lvl = self.scale_level(who, d, d.level);
        by.iter().filter(|(l, _)| *l <= lvl).max_by_key(|(l, _)| *l).map_or(d.range, |(_, feet)| SpellRange::Feet(*feet))
    }

    /// How far (tiles) `who` reaches with spell `d`: its range; a spell of the caster's range with
    /// an attack reaches a creature next to it (Vampiric Touch), one with a weapon attack as far as
    /// the weapon (True Strike).
    pub(in crate::runtime) fn spell_reach(&self, who: Who, d: &SpellDef) -> i32 {
        // (A travel spell in a fight with a range of Self or Sight: any square of the map.)
        if d.hops_anywhere() {
            return HOP_ANYWHERE;
        }
        if d.range != SpellRange::Caster {
            return self.spell_range(who, d).tiles();
        }
        if d.parts.iter().any(|p| matches!(p, SpellPart::WeaponAttack)) {
            return self.attack_specs(who).first().map_or(1, |s| if s.ranged { s.long.max(s.range) } else { s.reach.max(1) });
        }
        if d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. })) {
            return 1;
        }
        0
    }

    /// Who a spell aimed at `at` affects in a fight.
    pub(in crate::runtime) fn spell_targets(&self, who: Who, d: &SpellDef, slot: u32, at: CastAt) -> Result<(Vec<Who>, TilePos), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let reach = self.spell_reach(who, d);
        // (From the caster's space; to a target's nearest tile.)
        let dist = |t: TilePos| self.dist_to(who, t);
        let point = match at {
            CastAt::On(w) => self.who_tile(w),
            CastAt::Tile(t) => t,
        };
        let point_dist = match at {
            CastAt::On(w) => self.who_dist(who, w),
            CastAt::Tile(t) => dist(t),
        };
        if matches!(at, CastAt::On(w) if self.walled_in(who, w)) {
            return Err("Out of reach: inside a creature");
        }
        if !d.self_only() && point_dist > reach.max(1) {
            return Err(if reach <= 1 { "Touch it: stand next to it" } else { "Out of range" });
        }
        // (Misty Step: "an unoccupied space you can see"; Call Lightning: "a point you can see".)
        if self.place_unseen(who, d, at) {
            return Err("You can't see them");
        }
        // (A wall that acts on those in its line when it appears, Tsunami: the line across the aimed tile.)
        if let Some(feet) = d.wall_acts() {
            let line = self.wall_line(who, point, (feet / 5).max(2) as i32);
            let hit: Vec<Who> = c.order.iter().filter(|f| !f.out && f.who != who).map(|f| f.who).filter(|w| self.who_space(*w).iter().any(|p| line.contains(p)) && d.allows_type(&self.who_kind(*w)) && !self.parted(who, *w)).collect();
            return Ok((hit, point));
        }
        if let Some(area) = d.area {
            let tiles = self.area_tiles(who, d, point);
            let self_origin = d.range == SpellRange::Caster && matches!(area.shape, Shape::Sphere | Shape::Cylinder | Shape::Cone | Shape::Line | Shape::Cube);
            // (A spell for some creature types alone: the others are left out.)
            let mut hit: Vec<Who> = c.order.iter().filter(|f| !f.out && !(self_origin && f.who == who)).map(|f| f.who).filter(|w| self.who_space(*w).iter().any(|p| tiles.contains(p)) && d.allows_type(&self.who_kind(*w)) && self.may_be_taken(who, d, *w)).collect();
            // (Of the caster's choice, Slow's six, Mass Cure Wounds': foes for a spell that harms, else its own side; those who
            // need it, those nearest the middle first.)
            if let Some(n) = d.target_count(slot) {
                hit.retain(|w| self.willing(who, *w) != d.offensive() && self.gains_from(d, slot, *w));
                hit.sort_by_key(|w| (self.need_of(d, *w), self.dist_to(*w, point)));
                hit.truncate(n as usize);
            }
            return Ok((hit, point));
        }
        if d.self_only() {
            return Ok((vec![who], point));
        }
        // (A summons appears at an empty tile, a teleport goes to one.)
        let target = match at {
            CastAt::On(w) => w,
            CastAt::Tile(t) => match self.who_at(t) {
                Some(w) => w,
                None if self.object_hidden(who, d, at) => return Err("No line of sight"),
                None if d.aims_at_tile() || self.may_strike_wall(d, t) => return Ok((Vec::new(), point)),
                None => return Err("No one there"),
            },
        };
        // (A spell for some creature types alone: Animal Friendship's beasts.)
        if !d.allows_type(&self.who_kind(target)) {
            return Err("Not a creature this spell works on");
        }
        // (Arcane Hand's Grasping Hand: a Huge or smaller one; its crushing: only the one it holds.)
        if d.up_to_size().is_some_and(|z| self.who_size(target) > z) {
            return Err("Too big");
        }
        if d.for_held() && !self.holds_with(who, d, target) {
            return Err("It doesn't hold that one");
        }
        // ("Another creature"; "a creature that you can see within range".)
        if target == who && d.parts.contains(&SpellPart::NotCaster) {
            return Err("Not on yourself");
        }
        if self.walled_in(who, target) {
            return Err("Out of reach: inside a creature");
        }
        if !self.may_be_taken(who, d, target) {
            return Err("You can't see them");
        }
        // Charmed: no harmful spell (an attack or a save) at the charmer.
        if self.charmed_by(who) == Some(target) && d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. } | SpellPart::Save { .. })) {
            return Err("Charmed");
        }
        // (Darts and rays: Magic Missile's, Scorching Ray's each its own attack roll.)
        let darts = !d.parts.iter().any(|p| matches!(p, SpellPart::Save { .. })) && d.parts.iter().any(|p| matches!(p, SpellPart::Damage { .. }));
        let mut targets = vec![target];
        if let Some(n) = d.target_count(slot).map(|n| n as usize) {
            if darts {
                // (Magic Missile, Scorching Ray: every dart or ray at the target.)
                targets = vec![target; n.max(1)];
            } else {
                // More creatures of the target's side within range, nearest first.
                let side = c.fighter(target).map(|f| f.side);
                // (Or within so many feet of the first, wherever the caster is: Chain Lightning leaps.)
                let near = d.parts.iter().find_map(|p| if let SpellPart::NearFirst { feet } = p { Some((*feet / 5) as i32) } else { None });
                let (from, far) = near.map_or((who, reach.max(1)), |n| (target, n));
                let mut more: Vec<Who> = c.order.iter().filter(|f| !f.out && f.who != target && Some(f.side) == side).map(|f| f.who).filter(|w| self.who_dist(from, *w) <= far && d.allows_type(&self.who_kind(*w)) && (near.is_some() || self.may_be_taken(who, d, *w)) && self.gains_from(d, slot, *w)).collect();
                more.sort_by_key(|w| (self.need_of(d, *w), self.who_dist(from, *w)));
                targets.extend(more.into_iter().take(n.saturating_sub(1)));
            }
        }
        Ok((targets, point))
    }

    /// Whether spell `d` cast by `who` may take `w` at all: not its caster (`SpellPart::NotCaster`), nor one the caster can't
    /// see (`SpellPart::InSight`; itself always).
    pub(in crate::runtime) fn may_be_taken(&self, who: Who, d: &SpellDef, w: Who) -> bool {
        if w == who {
            return !d.parts.contains(&SpellPart::NotCaster);
        }
        // (Out of the world, Etherealness: nothing passes between it and another.)
        if self.parted(who, w) {
            return false;
        }
        !d.parts.contains(&SpellPart::InSight) || self.can_see(who, w)
    }

    /// Whether spell `d` asks for a place its caster sees (`SpellDef::place_in_sight`) and `who` doesn't see the one at `at`: of a
    /// creature's space one tile is enough.
    pub(in crate::runtime) fn place_unseen(&self, who: Who, d: &SpellDef, at: CastAt) -> bool {
        d.place_in_sight()
            && match at {
                CastAt::On(w) => !self.who_space(w).into_iter().any(|t| self.sees_place(who, t)),
                CastAt::Tile(t) => !self.sees_place(who, t),
            }
    }

    /// Whether the AI's `who` may cast spell `d` at `w`: `w` can be taken and stands where the spell may be aimed.
    pub(super) fn may_aim_at(&self, who: Who, d: &SpellDef, w: Who) -> bool {
        self.may_be_taken(who, d, w) && !self.place_unseen(who, d, CastAt::On(w))
    }

    /// Whether spell `d` asks for a place its caster sees (`SpellPart::PlaceInSight`) and `who`, casting it outside a fight, where no place
    /// is picked, sees none around it within the spell's range (at most twelve tiles).
    pub(in crate::runtime) fn no_place_seen(&self, who: Who, d: &SpellDef) -> bool {
        if d.hops() || !d.place_in_sight() {
            return false;
        }
        let (at, r) = (self.who_tile(who), self.spell_reach(who, d).clamp(1, 12));
        !(-r..=r).any(|y| (-r..=r).any(|x| self.sees_place(who, (at.0 + x, at.1 + y))))
    }

    /// Whether spell `d` at slot level `slot` would do anything for `w`: not Aid for one whose hit point maximum the same spell has
    /// raised by as much already.
    pub(in crate::runtime) fn gains_from(&self, d: &SpellDef, slot: u32, w: Who) -> bool {
        let Some(by) = d.parts.iter().find_map(|p| if let SpellPart::RaiseMaxHp { by_level } = p { Some(by_level) } else { None }) else { return true };
        let most = crate::skills::dice_at(by, slot.max(d.level)).and_then(|x| crate::srd::Expr::parse(x).ok()).map_or(0, |e| e.range(&crate::srd::dice::NoMods).1 as i32);
        let mark = format!("{}@", d.id);
        !self.who_conditions(w).iter().any(|a| a.source.starts_with(&mark) && matches!(a.buff, Some(conditions::Buff::MoreMaxHp { hp }) if hp >= most))
    }

    /// For choosing whom spell `d` takes: 0 for one it does something for, 1 for one with all its hit points when it only heals.
    pub(in crate::runtime) fn need_of(&self, d: &SpellDef, w: Who) -> u8 {
        let (hp, max) = self.who_hp(w);
        (d.heals() && hp >= max && !d.parts.iter().any(|p| matches!(p, SpellPart::TempHp { .. } | SpellPart::RaiseMaxHp { .. } | SpellPart::ShortRest | SpellPart::Buff { .. }))) as u8
    }

    /// Casts spell `id` of the current fighter at slot level `slot` (0 = a cantrip) at `at`:
    /// the cost and the slot paid, the targets resolved. `scroll`: cast from a scroll (no slot).
    pub(in crate::runtime) fn cast_spell_in_fight(&mut self, id: &str, slot: u32, at: CastAt, scroll: bool) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let who = c.current().who;
        // (The mode chosen for it, `SpellPart::Mode`: its parts as cast in it; once cast, the next spell starts at
        // the first.)
        // Hex over to a new creature keeps the one it was cast in.
        let mode = Some(slot).filter(|s| *s == 0 && !scroll).and_then(|_| self.again_mode(who, id)).unwrap_or(self.resolving.mode);
        let mut d = self.project.db.spell(id).map(|d| d.in_mode(mode)).ok_or("No such spell")?;
        // (Used again without a slot, `SpellPart::Again`: its row's slot 0; the dice of the slot it was cast with.)
        let again = if d.level > 0 && slot == 0 && !scroll { self.again_slot(who, id) } else { None };
        if let (Some(_), Some((_, _, feet))) = (again, d.again()) {
            if feet > 0 {
                d.range = crate::skills::SpellRange::Feet(feet);
            }
        }
        if again.is_none() && d.casting == crate::skills::SpellCast::AfterHit {
            return Err("Cast it right after a melee hit");
        }
        if again.is_none() && self.raging(who) {
            return Err("No spells while raging");
        }
        // (Etherealness: over whenever its caster likes; Gaseous Form: a Magic action.)
        if again.is_none() && !scroll {
            let acts = self.harmless(who);
            if acts && self.fight.as_ref().is_some_and(|c| c.turn.action) {
                return Err("Action used");
            }
            if self.steps_back(who, &d) {
                if let Some(c) = &mut self.fight {
                    c.turn.action |= acts;
                }
                return Ok(());
            }
        }
        if self.harmless(who) {
            return Err("Not in this shape");
        }
        // (Inside a creature: nothing is laid or called up outside it.)
        let outside = |p: &SpellPart| matches!(p, SpellPart::Summon { .. }) || matches!(p, SpellPart::Lasting { effect } if !effect.follows);
        if self.swallowed(who) && (d.wall_acts().is_some() || d.parts.iter().any(outside)) {
            return Err("Out of reach: inside a creature");
        }
        let c = self.fight.as_ref().ok_or("No fight")?;
        let asked_slot = slot;
        let slot = match again {
            Some(s) => s,
            None if d.level == 0 => 0,
            None => slot.max(d.level),
        };
        // (A mode for higher slots alone, Create Undead's Mummies.)
        if self.project.db.spell(id).is_some_and(|s| slot < s.mode_from(mode)) {
            return Err("A higher spell slot is needed");
        }
        // (Its area as large as the slot makes it: Fog Cloud.)
        d = d.at_slot(slot);
        let casting = match (again, d.again()) {
            (Some(_), Some((c, _, _))) => c,
            _ => self.cast_time(who, &d),
        };
        let t = &c.turn;
        // (Quickened Spell: a spell of an action takes the bonus action.)
        let quick = !scroll && again.is_none() && casting == crate::skills::SpellCast::Action && c.fighter(who).is_some_and(|f| f.fx.quicken);
        if quick && t.bonus {
            return Err("Bonus action used");
        }
        // (Fast Hands: a magic item's spell takes the bonus action while it is free; not a scroll's.)
        let hands = self.resolving.item.is_some() && casting == crate::skills::SpellCast::Action && self.utilizes_with_bonus(who);
        match casting {
            crate::skills::SpellCast::Action if quick || hands => {}
            crate::skills::SpellCast::Bonus if t.bonus => return Err("Bonus action used"),
            crate::skills::SpellCast::Reaction if c.fighter(who).is_some_and(|f| !self.may_react(f)) => return Err("Reaction used"),
            crate::skills::SpellCast::Action if t.action => return Err("Action used"),
            // (The hero's opening spell of a minute, begun before the foes noticed: its first turn.)
            crate::skills::SpellCast::Minutes(_) if who == Who::HERO && c.long_cast.as_deref() == Some(id) => {}
            crate::skills::SpellCast::Minutes(_) => return Err("Too long to cast in a fight"),
            _ => {}
        }
        if scroll && t.action && !hands {
            return Err("Action used");
        }
        // (Silence: no verbal component inside; a costly component must be at hand. Used again, it
        // isn't cast: neither.)
        if again.is_none() && d.verbal() && self.silenced(who) {
            return Err("Silence: no words of magic here");
        }
        if self.in_antimagic(who) {
            return Err("Antimagic: no magic works here");
        }
        if !scroll && again.is_none() && !self.has_costly(who, &d) {
            return Err("Its costly component is missing");
        }
        // (Heat Metal used again: only on one that still touches the metal.)
        if again.is_some() && d.parts.iter().any(|p| matches!(p, SpellPart::ThenSave { lets_go: true, .. })) && matches!(at, CastAt::On(w) if self.let_go_of(w, &self.spell_source(who, &d))) {
            return Err("It dropped the metal");
        }
        // ("If the object is within range": on later turns Heat Metal's caster needn't see who holds it.)
        if again.is_some() && d.parts.iter().any(|p| matches!(p, SpellPart::ThenSave { lets_go: true, .. })) {
            d.parts.retain(|p| *p != SpellPart::InSight);
        }
        // (Arcane Hand moved: only where it appeared had to be seen.)
        if again.is_some() {
            d.parts.retain(|p| *p != SpellPart::PlaceInSight { cast_only: true });
        }
        let option_slot = if again.is_some() { asked_slot } else { slot };
        if !scroll && !self.cast_options(who).iter().any(|(s, l)| s == id && *l == option_slot) {
            return Err(self.cast_refusal(who, id, "You can't cast that spell"));
        }
        // (SRD 5.2.1, *One Spell with a Spell Slot per Turn*: a second slot on the same turn is refused; a cantrip, a
        // scroll, a monster's innate spell, a spell used again spend none.)
        let uses_slot = !scroll && again.is_none() && slot >= 1 && !self.monster_innate(who, id);
        if !slot_allowed(self.fight.as_ref().is_some_and(|c| c.turn.slot_spent), uses_slot) {
            return Err("One spell slot a turn");
        }
        // (A spell whose casting only begins it, Produce Flame's flame: on the caster; its attack comes later.)
        let begins = again.is_none() && d.again().is_some_and(|a| !a.1);
        // (Flaming Sphere: it appears where it is aimed, and used again it rolls from there.)
        let rolls = d.parts.iter().any(|p| matches!(p, SpellPart::Lasting { effect } if effect.rolls > 0));
        let aimed = match at {
            CastAt::On(w) => self.who_tile(w),
            CastAt::Tile(t) => t,
        };
        let source = self.spell_source(who, &d);
        // (Moonbeam used again: its area goes there, and acts on whom it comes over.)
        let steers = again.is_some() && d.steered().is_some();
        if steers {
            self.can_steer(&source, aimed)?;
        }
        let (targets, point) = match (rolls, begins) {
            _ if steers => (Vec::new(), aimed),
            (true, true) if self.dist_to(who, aimed) > self.spell_reach(who, &d) => return Err("Out of range"),
            (true, true) => (Vec::new(), aimed),
            (true, false) => {
                let (to, hit) = self.roll_way(&source, aimed)?;
                (hit.into_iter().collect(), to)
            }
            (false, true) => (Vec::new(), self.who_tile(who)),
            _ => self.spell_targets(who, &d, slot, at)?,
        };
        // (Misty Step, Teleport in a fight: the square must be free, walkable and unoccupied, or nothing is paid.)
        if again.is_none() && d.hops() && !self.hop_free(point) {
            return Err("Not a free square");
        }
        // (An area may lie where nobody stands: a Fireball at the straw, SRD 5.2.1 asks for a point alone. The AI never wastes one so.)
        if targets.is_empty() && !begins && d.area.is_none() && !d.aims_at_tile() && !self.may_strike_wall(&d, point) && !d.on_caster() && !d.parts.iter().any(|p| matches!(p, SpellPart::Script { .. })) {
            return Err("No one there");
        }
        let spent = if again.is_some() {
            false
        } else if self.monster_casting(who).is_some() {
            self.monster_pay(who, id, slot)
        } else if !scroll && slot >= 1 {
            self.spend_slot(who, slot);
            true
        } else {
            false
        };
        if let Some(c) = &mut self.fight {
            c.turn.slot_spent |= spent;
            match (scroll, casting) {
                (false, crate::skills::SpellCast::Action) if quick => {
                    c.turn.bonus = true;
                    if let Some(f) = c.fighter_mut(who) {
                        f.fx.quicken = false;
                    }
                }
                (true, _) if hands => c.turn.bonus = true,
                (true, _) | (_, crate::skills::SpellCast::Action) => c.turn.action = true,
                (_, crate::skills::SpellCast::Bonus) => c.turn.bonus = true,
                (_, crate::skills::SpellCast::Reaction) => {
                    if let Some(f) = c.fighter_mut(who) {
                        f.reacted = true;
                    }
                }
                _ => {}
            }
            // (SRD 5.2.1, *Hide*: a spell with a Verbal component gives the hider away.)
            if let Some(f) = c.fighter_mut(who).filter(|_| d.verbal() && again.is_none()) {
                f.hidden = false;
            }
        }
        // (Casting ends its own Invisibility and Sanctuary, SRD 5.2.1; what it casts on itself now is new.)
        if again.is_none() {
            self.acted_openly(who);
        }
        let name = self.who_name(who);
        let slot_text = if again.is_some() { format!(" ({})", crate::lang::tr_ui("again")) } else if slot >= 1 { format!(" ({} {slot})", crate::lang::tr_ui("slot")) } else { String::new() };
        let dc = if d.parts.iter().any(|p| matches!(p, SpellPart::Save { .. })) { format!(" {} {}", crate::lang::tr_ui("DC"), self.spell_dc(who)) } else { String::new() };
        let mode_text = self.project.db.spell(id).and_then(|s| s.modes().get(mode).map(|m| format!(" [{}]", crate::lang::tr(m)))).unwrap_or_default();
        self.fight_log(format!("{name}: {}{mode_text}{slot_text}{dc}", crate::lang::tr(&d.name)));
        // (Slow: gestures too slow for the spell; what it cost is spent.)
        if again.is_none() && d.somatic() && self.gestures_fail(who) {
            self.resolving.mode = 0;
            return Ok(());
        }
        // The look: a projectile to the point, the impact there.
        let ts = self.ts();
        // (From the caster's hand to the chest of the one it is cast at, or to the ground, a deck's top, where an
        // area's middle is.)
        let attack = d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. }));
        // (The impact shows when the bolt gets there: this one, or a spell attack's below.)
        let shots = self.effects.projectiles.len();
        if let (Some(p), false) = (&d.visual.projectile, attack || (rolls && !begins)) {
            let (hand, _) = self.body_points(who, false);
            let to = match targets.first().filter(|t| d.area.is_none() && **t != who) {
                Some(&t) => self.body_points(t, false).1,
                None => {
                    let g = feet_spot(point, ts);
                    crate::runtime::combat::Aloft { ground: g, height: self.deck_height(g) }
                }
            };
            self.fly_visual(hand, to, true, 1.0, crate::runtime::combat::ShotLook::Frames(p.clone()));
        }
        if !scroll && again.is_none() {
            self.use_costly(who, &d);
        }
        if rolls && again.is_some() {
            self.roll_area(&source, point);
            self.sphere_touches(&source, aimed);
        }
        let targets = if steers { self.steer_area(&source, &d, point) } else { targets };
        // (Arcane Hand does something else: what it held or shielded before, it lets go of.)
        if again.is_some() && !d.for_held() && d.parts.iter().any(|p| matches!(p, SpellPart::Again { one_at_a_time: true, .. })) {
            self.lets_go(&source);
        }
        if again.is_some() && d.moves_when_down() {
            self.curse_goes_over(who, &d, slot, &targets, point);
        } else if again.is_some() {
            // (Used again: no casting to counter; only the parts that act on targets.)
            self.spell_on(who, &d, slot, &targets, Some(point), true);
        } else if !self.counter_spell(who, &d, slot, &targets, point) {
            // (Counterspell: a foe may stop it; its slot comes back then, SRD 5.2.1.)
            self.resolve_spell(who, &d, slot, &targets, Some(point));
        }
        self.spell_impact_from(&d, feet_spot(point, ts), shots);
        self.resolving.mode = 0;
        Ok(())
    }

    /// Whether the spell `who` casts with gestures comes to nothing (`Buff::SomaticFails`: Slow, "a 25 percent chance the spell
    /// fails"), said in the fight's log.
    pub(super) fn gestures_fail(&mut self, who: Who) -> bool {
        let percent = conditions::buffs(self.who_conditions(who)).filter_map(|b| if let conditions::Buff::SomaticFails { percent } = b { Some(*percent) } else { None }).max().unwrap_or(0);
        if percent == 0 {
            return false;
        }
        let roll = crate::srd::dice::die(100);
        let fails = roll <= percent;
        self.fight_log(format!("{}: {} ({roll}/{percent})", self.who_name(who), crate::lang::tr_ui(if fails { "too slow, the spell fails" } else { "the gestures succeed" })));
        fails
    }

    /// The effect spell `d` shows where it lands (None: none of its own).
    fn impact_sprite(d: &SpellDef) -> Option<crate::events::FxSprite> {
        (!d.visual.impact.is_empty()).then(|| {
            let scale = if d.visual.impact_scale > 0.0 { d.visual.impact_scale } else { 1.0 };
            crate::events::FxSprite { texture: d.visual.impact.clone(), fps: 14.0, scale, light: 3.0, ..Default::default() }
        })
    }

    /// A spell's impact effect and sound where it lands (an area: a burst of its size).
    pub(in crate::runtime) fn spell_impact(&mut self, d: &SpellDef, at: Vec2) {
        self.spell_impact_from(d, at, usize::MAX);
    }

    /// [`Self::spell_impact`] whose effect waits for the bolt launched since there were `shots` shots flying
    /// (the sound plays at once, as the spell is cast; the rolls are made already).
    pub(in crate::runtime) fn spell_impact_from(&mut self, d: &SpellDef, at: Vec2, shots: usize) {
        if !d.visual.sound.is_empty() {
            self.audio.play(&d.visual.sound);
        } else {
            self.audio.play(&self.project.config.sfx.attack);
        }
        let sprite = Self::impact_sprite(d);
        if sprite.is_some() || d.area.is_some() {
            self.impact_on_arrival(shots, crate::runtime::combat::Impact { sprite, at });
        }
    }

    /// What a spell does to each of `targets` (in or out of a fight): a spell attack (its damage on
    /// a hit) or a saving throw (half or none), then damage, healing, temporary hit points,
    /// conditions and buffs for its duration (with the spell as their source), light, unlocking,
    /// a script; concentration starts.
    pub(in crate::runtime) fn resolve_spell(&mut self, caster: Who, d: &SpellDef, slot: u32, targets: &[Who], point: Option<TilePos>) {
        self.spell_on(caster, d, slot, targets, point, false);
    }

    /// [`Self::resolve_spell`]; `again`: a lasting area's parts acting again on `targets` (no new
    /// concentration, nothing that acts once).
    pub(in crate::runtime) fn spell_on(&mut self, caster: Who, d: &SpellDef, slot: u32, targets: &[Who], point: Option<TilePos>, again: bool) {
        // (A caster of several classes: the ability of the class the spell is prepared for.)
        let set = self.resolving.ability.get().is_none();
        if set {
            self.resolving.ability.set(self.spell_class_ability(caster, &d.id));
        }
        // (As the slot makes it: how long it lasts, its boons' dice.)
        let d = &d.clone().at_slot(slot);
        self.blamed(Some(caster), |g| g.spell_parts_on(caster, d, slot, targets, point, again));
        if set {
            self.resolving.ability.set(None);
        }
    }

    /// Whether `t` lets a spell of `caster`'s take effect: the caster, whoever is on its side in the fight, a fellow of the
    /// party outside one.
    pub(super) fn willing(&self, caster: Who, t: Who) -> bool {
        let sides = self.fight.as_ref().and_then(|c| Some((c.fighter(caster)?.side, c.fighter(t)?.side)));
        t == caster || sides.map_or_else(|| self.in_party(caster) && self.in_party(t), |(a, b)| a == b)
    }

    /// How `t` makes the saving throw against spell `d` by its type or size (`SpellPart::SaveOf`); None: as anyone.
    fn save_how(&self, d: &SpellDef, t: Who) -> Option<crate::skills::SaveHow> {
        d.parts.iter().find_map(|p| match p {
            SpellPart::SaveOf { types, from_size, how } => (crate::skills::type_matches(&self.who_kind(t), types) || from_size.is_some_and(|z| self.who_size(t) >= z)).then_some(*how),
            _ => None,
        })
    }

    /// Whether `t` can't see a pattern of light around it (`SpellPart::Seen`): blinded, or in fog or magical darkness.
    fn blind_to_spell(&self, t: Who) -> bool {
        conditions::rules(self.who_conditions(t)).blinded || self.who_space(t).iter().all(|p| self.area_obscures(*p).is_some())
    }

    /// Whether `t` is small enough to be pushed or pulled by the save action being resolved (`StatAction::push_size`).
    fn push_fits(&self, t: Who) -> bool {
        self.effect_fits(t) && self.resolving.action.as_ref().and_then(|a| a.push_size).is_none_or(|z| self.who_size(t) <= z)
    }

    /// Whether `t` is small enough for what the save action being resolved does besides its damage (`StatAction::effect_size`).
    fn effect_fits(&self, t: Who) -> bool {
        self.resolving.action.as_ref().and_then(|a| a.effect_size).is_none_or(|z| self.who_size(t) <= z)
    }

    fn spell_parts_on(&mut self, caster: Who, d: &SpellDef, slot: u32, targets: &[Who], point: Option<TilePos>, again: bool) {
        // (What a destroyed section of its wall leaves comes later: `areas.rs`.)
        let d = &d.clone().standing();
        let lvl = self.scale_level(caster, d, slot);
        let dice_of = |g: &Game, by: &[(u32, String)]| crate::skills::dice_at(by, lvl).map(|x| g.spell_dice(caster, x));
        let roll = |dice: &str| crate::srd::Expr::parse(dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
        let attack = d.parts.iter().find_map(|p| if let SpellPart::Attack { ranged, miss_half } = p { Some((*ranged, *miss_half)) } else { None });
        let save = d.parts.iter().find_map(|p| if let SpellPart::Save { ability, half, .. } = p { Some((*ability, *half)) } else { None });
        let fought = d.parts.iter().any(|p| matches!(p, SpellPart::Save { fought: true, .. }));
        let damage = d.parts.iter().find_map(|p| if let SpellPart::Damage { by_level, damage_type } = p { Some((by_level.clone(), *damage_type)) } else { None });
        let source = self.spell_source(caster, d);
        let secs = spell_secs(d);
        let dc = self.spell_dc(caster);
        // (Agonizing Blast, Empowered Evocation: a modifier more; Sculpt Spells spares allies;
        // Potent Cantrip halves a saved cantrip.)
        let dmg_bonus = self.spell_damage_bonus(caster, d);
        let with_bonus = |x: String| if dmg_bonus == 0 { x } else { format!("{x}{dmg_bonus:+}") };
        let sculpt = self.who_traits(caster).is_some_and(|t| t.riders.iter().any(|e| matches!(e, crate::classes::FeatureEffect::Sculpt { school } if school.eq_ignore_ascii_case(&d.school))));
        let potent = d.level == 0 && self.who_traits(caster).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::PotentCantrip));
        // (The class features' bonus: on the first damage only, of a spell that deals two kinds.)
        let first_damage = d.parts.iter().position(|p| matches!(p, SpellPart::Damage { .. }));
        let bonus_on = |k: usize, x: String| if Some(k) == first_damage { with_bonus(x) } else { x };
        // A save spell rolls each of its damage parts once for everyone (the SRD's areas).
        let shared: Vec<Option<i32>> = d
            .parts
            .iter()
            .enumerate()
            .map(|(k, p)| match (p, &save) {
                (SpellPart::Damage { by_level, .. }, Some(_)) => dice_of(self, by_level).map(|x| roll(&bonus_on(k, x))),
                _ => None,
            })
            .collect();
        let weapon = d.parts.iter().any(|p| matches!(p, SpellPart::WeaponAttack));
        // (An ability check in place of the save, and a DC of its own: Maze.)
        let (skill, own_dc) = d.parts.iter().find_map(|p| if let SpellPart::Repeat { skill, dc, .. } = p { Some((skill.clone(), *dc)) } else { None }).unwrap_or_default();
        let repeat = d.parts.iter().find_map(|p| if let SpellPart::Repeat { ability, then, damage, of, start, kept, hurt, no_turns, .. } = p { Some((*ability, *then, *damage, *of, *start, *kept, *hurt, *no_turns)) } else { None });
        // (Weird: other dice than the first; Ensnaring Strike: the damage alone, no save.)
        let (repeat_dice, no_save) = d.parts.iter().find_map(|p| if let SpellPart::Repeat { by_level, damage_type, no_save, .. } = p { Some(((!by_level.is_empty()).then(|| (by_level.clone(), *damage_type)), *no_save)) } else { None }).unwrap_or((None, false));
        // (Entangle, Web: what it holds with can be broken against the spell's DC.)
        let escape = if d.parts.contains(&SpellPart::Escape) { dc } else { 0 };
        // (Prayer of Healing: whom it gives a short rest.)
        let mut rested: Vec<Who> = Vec::new();
        // (Whom it hurt without an attack roll: their Hellish Rebuke, after it.)
        let mut hurt: Vec<Who> = Vec::new();
        self.resolving.dealt = 0;
        let drain = d.parts.iter().any(|p| matches!(p, SpellPart::Drain));
        // (Sleep: a creature that doesn't sleep succeeds on every save against it.)
        let sleep = repeat.is_some_and(|r| r.1 == Some(Condition::Unconscious));
        if d.concentration && !again {
            self.begin_concentration(caster, &source, secs);
        }
        // Summoning again: the creatures the caster's earlier casting of this spell brought
        // vanish (one familiar at a time); Animate Dead's castings add up.
        if !again && d.parts.iter().any(|p| matches!(p, SpellPart::Summon { hours: 0, .. })) {
            self.end_summons_of(&source);
        }
        // (A lasting area whose parts act only later: Spirit Guardians, Spike Growth; a spell whose
        // casting only begins it: Produce Flame.)
        let later = !again && d.parts.iter().any(|p| matches!(p, SpellPart::Lasting { effect } if effect.later) || matches!(p, SpellPart::Again { at_once: false, .. }));
        let mut targets: Vec<Who> = if later { Vec::new() } else { targets.to_vec() };
        // (A push away: the farthest first, so the ones in front don't stand in the way of those behind.)
        let origin = self.spell_origin(caster, d, point);
        if d.parts.iter().any(|p| matches!(p, SpellPart::Push { toward: false, .. })) {
            targets.sort_by_key(|w| std::cmp::Reverse(self.dist_to(*w, origin)));
        }
        // (Pulled close: the nearest first, for the same reason.)
        if d.parts.iter().any(|p| matches!(p, SpellPart::Push { toward: true, .. })) {
            targets.sort_by_key(|w| self.dist_to(*w, origin));
        }
        // (Sculpt Spells, SRD 5.2.1: the caster's allies in the area, 1 + the spell's level of them, nearest
        // first, are spared.)
        let spared: Vec<Who> = if sculpt && save.is_some() {
            let side = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).map(|f| f.side);
            let mut allies: Vec<Who> = targets.iter().copied().filter(|t| *t != caster && side(*t).is_some() && side(*t) == side(caster)).collect();
            allies.sort_by_key(|w| self.who_dist(caster, *w));
            allies.truncate(1 + d.level as usize);
            allies
        } else {
            Vec::new()
        };
        // (Mass Heal: one amount for all of them, the one who lacks the most first.)
        let mut to_divide = d.parts.iter().find_map(|p| if let SpellPart::Heal { by_level, divided: true } = p { Some(dice_of(self, by_level).map_or(0, |x| roll(&x))) } else { None });
        let lacks = |g: &Game, w: Who| (g.who_hp(w).1 - g.who_hp(w).0).max(0);
        if to_divide.is_some() {
            targets.sort_by_key(|w| std::cmp::Reverse(lacks(self, *w)));
        }
        // (Whom a Sanctuary kept from this spell or not: one save a spell, however many darts.)
        let mut warded: Vec<(Who, bool)> = Vec::new();
        // (What a bolt does to its target, all of it, is seen when it arrives: until the next target.)
        let (outer, mut bolt) = (self.shown.hold, None);
        for &t in &targets {
            self.shown.hold = outer;
            if self.fight.as_ref().and_then(|c| c.fighter(t)).is_some_and(|f| f.out) {
                continue;
            }
            if !warded.iter().any(|x| x.0 == t) {
                let kept = !weapon && self.sanctuary_from_spell(caster, t, d);
                warded.push((t, kept));
            }
            if warded.contains(&(t, true)) {
                continue;
            }
            self.time_stop_broken(caster, t);
            // (Hypnotic Pattern: nothing to one who can't see it.)
            if d.parts.contains(&SpellPart::Seen) && self.blind_to_spell(t) {
                let line = format!("{}: {}", self.who_name(t), crate::lang::tr_ui("can't see it"));
                self.fight_log(line);
                continue;
            }
            // (Prayer of Healing: once until its next long rest.)
            if d.parts.contains(&SpellPart::ShortRest) && self.sheet(t).is_some_and(|s| s.spent.contains_key(&once_a_rest(&d.id))) {
                let line = format!("{}: {}", self.who_name(t), crate::lang::tr_ui("no effect before a long rest"));
                if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
                continue;
            }
            if spared.contains(&t) {
                let tname = self.who_name(t);
                self.fight_log(format!("{tname}: {}", crate::lang::tr_ui("Sculpt Spells")));
                continue;
            }
            // (Globe of Invulnerability, Antimagic Field: a spell cast from outside has no effect inside.)
            if let Some(ward) = self.warded_from(caster, t, slot.max(d.level)) {
                let tname = self.who_name(t);
                let by = self.project.db.spell(&ward).map_or(ward.clone(), |w| crate::lang::tr(&w.name));
                let line = format!("{tname}: {} ({by})", crate::lang::tr_ui("no effect"));
                if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
                continue;
            }
            let mut landed = true;
            // (What it takes of this spell's damage, by type: `LowerMaxHp`.)
            let mut taken = super::Taken::new();
            self.resolving.taken.clear();
            if weapon {
                landed = self.spell_weapon_attack(caster, t, d, lvl);
            }
            if let Some((ranged, miss_half)) = attack {
                let dice = damage.as_ref().and_then(|(by, _)| dice_of(self, by)).map(with_bonus).unwrap_or_else(|| "0".into());
                let range = d.range.tiles().max(1);
                let spec = AttackSpec {
                    name: crate::lang::tr(&d.name),
                    bonus: self.spell_attack_bonus(caster),
                    dice,
                    damage_type: damage.as_ref().and_then(|x| x.1),
                    ranged,
                    reach: if ranged { 0 } else { range },
                    range: if ranged { range } else { 0 },
                    long: if ranged { range } else { 0 },
                    crit_on: 20,
                    projectile: d.visual.projectile.clone().map(crate::runtime::combat::ShotLook::Frames),
                    spell: true,
                    hit: crate::srd::HitKind::Magical,
                    ..Default::default()
                };
                self.resolving.missed = false;
                let shots = self.effects.projectiles.len();
                landed = self.make_attack(caster, t, &spec);
                bolt = self.shot_lands(shots);
                // (Acid Arrow: a miss splashes for half as much of the initial damage.)
                if !landed && miss_half && self.resolving.missed {
                    self.shown.hold = bolt.or(outer);
                    let n = roll(&spec.dice) / 2;
                    let line = format!("{}: {} ", self.who_name(t), crate::lang::tr_ui("splashed,"));
                    taken.extend(self.damage_said_of(line, t, &[(n, spec.damage_type)], Some(caster), crate::srd::HitKind::Magical));
                    hurt.push(t);
                }
                if let Some(feet) = d.parts.iter().find_map(|p| if let SpellPart::Leaps { feet } = p { Some(*feet) } else { None }).filter(|_| landed) {
                    self.leaps_on(caster, t, d, &spec, feet, slot.max(1));
                }
                self.shown.hold = bolt.or(outer);
            }
            taken.append(&mut self.resolving.taken);
            // (A creature may choose to fail a save, SRD 5.2.1: a willing one makes none against a new shape.)
            // (Calm Emotions: one of the caster's side lets it happen.)
            let willing = d.parts.iter().any(|p| matches!(p, SpellPart::Shape { .. } | SpellPart::Willing)) && self.willing(caster, t);
            let mut saved = false;
            let mut save_text = String::new();
            let mut missed_by = 0;
            if let Some((ability, _)) = save.filter(|_| !willing) {
                self.forces_save(caster, t);
                // Cover between the effect's origin and the target: +2 / +5 to a DEX save; total
                // cover keeps it out.
                let cover = if ability == Ability::Dex { self.cover_from(self.spell_origin(caster, d, point), caster, t) } else { Cover::None };
                if cover == Cover::Total && t != caster {
                    continue;
                }
                // (What the save is against: Brave, Fey Ancestry, Gnome Cunning.)
                self.resolving.save_against = d.parts.iter().find_map(|p| if let SpellPart::Condition { condition, .. } = p { Some(*condition) } else { None }).or(self.resolving.action.as_ref().and_then(|a| a.condition));
                self.resolving.magic_save = !d.id.starts_with("action:");
                if sleep && self.sleepless(t) {
                    saved = true;
                    save_text = crate::lang::tr_ui("doesn't sleep").into_owned();
                } else if d.parts.iter().any(|p| matches!(p, SpellPart::Spares { types } if crate::skills::type_matches(&self.who_kind(t), types))) {
                    // (Flesh to Stone: Constructs automatically succeed.)
                    saved = true;
                    save_text = format!("{} {}", ability.shown(), crate::lang::tr_ui("saved"));
                } else if self.save_how(d, t) == Some(crate::skills::SaveHow::Fails) {
                    // (Blight: a Plant creature automatically fails the save.)
                    save_text = format!("{} {}", ability.shown(), crate::lang::tr_ui("failed"));
                } else {
                    // (Charm Person: "with Advantage if you or your allies are fighting it".)
                    let extra = if fought && self.fight.is_some() && !self.willing(caster, t) { crate::srd::Mode::Advantage } else { crate::srd::Mode::Normal };
                    // (A construct against Shatter, a Large creature against Ensnaring Strike.)
                    let extra = extra.combine(match self.save_how(d, t) {
                        Some(crate::skills::SaveHow::Advantage) => crate::srd::Mode::Advantage,
                        Some(crate::skills::SaveHow::Disadvantage) => crate::srd::Mode::Disadvantage,
                        _ => crate::srd::Mode::Normal,
                    });
                    let rec = self.who_check_with(t, ability.id(), dc - cover.ac_bonus(), true, extra);
                    saved = rec.as_ref().is_some_and(|r| r.success == Some(true));
                    missed_by = rec.as_ref().map_or(0, |r| (dc - cover.ac_bonus()) as i64 - r.total);
                    let cover_text = if cover == Cover::None { String::new() } else { format!(" [{}]", crate::lang::tr_ui(cover.id())) };
                    save_text = format!("{} {}/{dc}{cover_text} {}", ability.shown(), rec.as_ref().map_or(0, |r| r.total + cover.ac_bonus() as i64), crate::lang::tr_ui(if saved { "saved" } else { "failed" }));
                }
                self.resolving.save_against = None;
                self.resolving.magic_save = false;
                landed = !saved;
            }
            // (Vampiric Touch: half the spell's damage back to the caster, what temporary hit points took of it too.)
            if drain && landed && (attack.is_some() || weapon) {
                let kind = damage.as_ref().and_then(|x| x.1);
                let dealt = taken.iter().filter(|x| x.1 == kind).map(|x| x.0).sum::<i32>() / 2;
                if dealt > 0 {
                    let cname = self.who_name(caster);
                    self.fight_log(format!("{cname}: +{dealt} HP"));
                    match (self.fight.is_none(), caster) {
                        (true, Who::HERO) => self.heal(dealt),
                        _ => self.combat_heal(caster, dealt),
                    }
                }
            }
            let tname = self.who_name(t);
            let kind = self.who_kind(t);
            // (`Only`: the parts after it act on this target or not, by its type and hit points then.)
            let mut gate = true;
            // (`OnSave`: the parts after it act on one that made its save, as if they had landed; `Repeat` where it was reached.)
            let (hit, mut repeats) = (landed, false);
            // (Whether what follows hangs on a roll: the spell's attack or save, or a save that comes later, `ThenSave`.)
            let mut tested = save.is_some() || attack.is_some();
            // (The damage parts already dealt with the first of them: one hit.)
            let mut dealt_to = 0;
            for (k, part) in d.parts.iter().enumerate() {
                // (Killed by an earlier part, Power Word Kill: nothing more acts on it.)
                if self.fight.as_ref().and_then(|c| c.fighter(t)).is_some_and(|f| f.out) || (t == Who::HERO && self.game_over.is_some()) {
                    break;
                }
                if let Some(ok) = part.admits(&kind, self.who_hp(t).0) {
                    let fits = !matches!(part, SpellPart::Only { up_to_size: Some(z), .. } if self.who_size(t) > *z) && !(matches!(part, SpellPart::Only { held: true, .. }) && !self.holds_with(caster, d, t));
                    (gate, landed) = (ok && fits, hit);
                    continue;
                }
                if *part == SpellPart::OnSave {
                    (gate, landed) = (saved, saved);
                    continue;
                }
                if !gate {
                    continue;
                }
                if let SpellPart::ThenSave { ability, lets_go } = part {
                    // (One the damage didn't touch, or that lies there from it, makes none.)
                    let burnt = damage.as_ref().is_none_or(|x| self.fight_defenses(t).apply_hit(10, x.1, crate::srd::HitKind::Magical) > 0);
                    if (tested && !landed) || !burnt || self.who_hp(t).0 <= 0 {
                        (tested, landed) = (true, false);
                        continue;
                    }
                    self.forces_save(caster, t);
                    self.resolving.magic_save = !d.id.starts_with("action:");
                    let rec = self.who_check(t, ability.id(), dc, true);
                    self.resolving.magic_save = false;
                    self.fight_log(format!("{tname}: {}", Self::save_said(*ability, rec.as_ref(), dc)));
                    (tested, landed) = (true, !rec.is_some_and(|r| r.success == Some(true)));
                    if landed && *lets_go && self.lets_go_of_metal(t, &source) {
                        landed = false;
                    }
                    continue;
                }
                match part {
                    SpellPart::Repeat { .. } => repeats = landed,
                    SpellPart::Damage { .. } if self.resolving.smite_rest => {}
                    SpellPart::Damage { .. } if k < dealt_to => {}
                    // (Of several types, Flame Strike's fire and radiant: one hit of the sum, one failed death save, one save for
                    // concentration. All of them up to the next part that asks something of the target.)
                    SpellPart::Damage { .. } if attack.is_none() && !weapon => {
                        dealt_to = (k..d.parts.len()).find(|x| d.parts[*x].gates()).unwrap_or(d.parts.len());
                        let mut parts: Vec<(i32, Option<crate::srd::DamageType>)> = Vec::new();
                        for (x, p) in d.parts.iter().enumerate().take(dealt_to).skip(k) {
                            let SpellPart::Damage { by_level, damage_type } = p else { continue };
                            let full = match shared.get(x).copied().flatten() {
                                Some(n) => n,
                                None => dice_of(self, by_level).map_or(0, |e| roll(&bonus_on(x, e))),
                            };
                            parts.push((full, *damage_type));
                        }
                        let half = save.is_some_and(|s| s.1) || potent;
                        // (Evasion: none on a passed DEX save, half on a failed one.)
                        let evasion = save.is_some_and(|s| s.0 == Ability::Dex) && self.who_traits(t).is_some_and(|tr| tr.evasion);
                        match (save.is_some(), saved, half, evasion) {
                            (false, _, _, _) | (true, false, _, false) => {}
                            (true, true, _, true) | (true, true, false, false) => parts.iter_mut().for_each(|p| p.0 = 0),
                            (true, true, true, false) | (true, false, _, true) => super::features::halve_whole(&mut parts),
                        }
                        let line = if save_text.is_empty() { format!("{tname}: ") } else { format!("{tname}: {save_text}, ") };
                        taken.extend(self.damage_said_of(line, t, &parts, Some(caster), crate::srd::HitKind::Magical));
                    }
                    SpellPart::Heal { by_level, divided } => {
                        // (Beacon of Hope: the most the dice can heal.)
                        let hope = conditions::buffs(self.who_conditions(t)).any(|b| matches!(b, conditions::Buff::Hope));
                        let most = |x: &str| crate::srd::Expr::parse(x).map(|e| e.range(&crate::srd::dice::NoMods).1.max(0)).unwrap_or(0) as i32;
                        let n = match to_divide.as_mut().filter(|_| *divided) {
                            Some(left) => {
                                let n = lacks(self, t).min(*left);
                                *left -= n;
                                // ("Creatures healed by this spell also …": nothing more for one it doesn't heal.)
                                gate = n > 0;
                                n
                            }
                            None => dice_of(self, by_level).map_or(0, |x| if hope { most(&x) } else { roll(&x) }),
                        };
                        if n > 0 && self.fight.is_some() {
                            self.fight_log(format!("{tname}: +{n} HP"));
                        }
                        if n > 0 {
                            match (self.fight.is_none(), t) {
                                (true, Who::HERO) => self.heal(n),
                                _ => self.combat_heal(t, n),
                            }
                        }
                    }
                    SpellPart::TempHp { by_level } => {
                        let n = dice_of(self, by_level).map_or(0, |x| roll(&x));
                        self.give_temp_hp(t, n);
                    }
                    SpellPart::RaiseMaxHp { by_level } => {
                        let n = dice_of(self, by_level).map_or(0, |x| roll(&x));
                        self.raise_max_hp(t, n, if d.duration_rounds == 0 { 0.0 } else { secs }, &source);
                    }
                    SpellPart::ShortRest => {
                        if let Some(s) = self.sheet_mut(t) {
                            s.spent.insert(once_a_rest(&d.id), 1);
                            rested.push(t);
                        }
                    }
                    SpellPart::Condition { condition, on_fail, rounds, until } => {
                        if *on_fail && !landed {
                            if !save_text.is_empty() && damage.is_none() {
                                self.fight_log(format!("{tname}: {save_text}"));
                                // (Said once a target: Divine Word's many conditions.)
                                save_text.clear();
                            }
                            continue;
                        }
                        let tag = self.who_tag(caster);
                        // (Its own rounds, Telekinesis' until the end of the caster's next turn, else the spell's.)
                        let secs = until.secs(if *rounds > 0 { *rounds } else { d.duration_rounds });
                        let turns_of = if until.on_target() { self.who_tag(t) } else { String::new() };
                        // (Divine Word's bands: a condition this casting already gave for longer stays as it is, unsaid.)
                        let held = self.who_conditions(t).iter().any(|a| a.condition == Some(*condition) && a.source == source && a.remaining.is_some_and(|r| r >= secs));
                        if held {
                            continue;
                        }
                        if let Some(l) = self.who_conditions_mut(t) {
                            conditions::apply_counted(l, &ConditionSpec::new(*condition, secs), &source, &turns_of);
                            conditions::set_origin(l, *condition, &tag, escape);
                        }
                        let saved_text = if save_text.is_empty() || damage.is_some() { String::new() } else { format!("{save_text}, ") };
                        self.fight_log(format!("{tname}: {saved_text}{}", crate::lang::tr_ui(condition.name())));
                        if damage.is_none() {
                            save_text.clear();
                        }
                    }
                    SpellPart::Stabilize => self.stabilize(t, ""),
                    SpellPart::Mend => self.mends(t),
                    SpellPart::Cure { conditions: list, contagion, exhaustion, curse, max_hp } => {
                        // (Remove Curse, Greater Restoration: every curse, and attunement to cursed items.)
                        if *curse {
                            let n = self.lift_curses(t);
                            if n > 0 {
                                self.fight_log(crate::lang::tr_ui("{}: curse ended").replacen("{}", &tname, 1));
                            }
                        }
                        // (Greater Restoration: what was taken off the hit point maximum too.)
                        if *max_hp {
                            self.give_back_max_hp(t);
                        }
                        // (Greater Restoration: a level of exhaustion too.)
                        if *exhaustion {
                            if let Some(l) = self.who_conditions_mut(t) {
                                let n = conditions::exhaustion(l);
                                if n > 0 {
                                    conditions::set_exhaustion(l, n - 1);
                                }
                            }
                        }
                        let ended = self.who_conditions_mut(t).and_then(|l| {
                            let c = list.iter().copied().find(|c| conditions::has(l, *c))?;
                            conditions::remove(l, c);
                            Some(c)
                        });
                        if let Some(c) = ended {
                            // (One line to translate: a language puts the condition where it goes.)
                            self.fight_log(crate::lang::tr_ui("{}: no longer {}").replacen("{}", &tname, 1).replacen("{}", &crate::lang::tr_ui(c.name()), 1));
                            // (Sight Rot ends with its blindness: Heal, Lesser Restoration.)
                            self.condition_ended_by_magic(t, c);
                        } else if *contagion {
                            self.cure_one_disease(t);
                        }
                    }
                    SpellPart::Buff { buff, on_caster, until, rounds, .. } => {
                        // (One on the caster alone lands once, after the targets.)
                        if *on_caster {
                            continue;
                        }
                        // (Whether it saved, for a spell that gives only this: Slow. Said once a target.)
                        if !save_text.is_empty() && damage.is_none() {
                            let what = if landed { format!(", {}", crate::lang::tr(&d.name)) } else { String::new() };
                            self.fight_log(format!("{tname}: {save_text}{what}"));
                            save_text.clear();
                        }
                        if tested && !landed {
                            continue;
                        }
                        // (Enhance Ability: the target's best score when none is set; Sanctuary's DC
                        // and Warding Bond's caster, Compulsion's.)
                        let mut buff = buff.clone();
                        // (Calm Emotions: its caster's own side is hostile to nobody it would become indifferent about.)
                        if buff == conditions::Buff::Indifferent && self.willing(caster, t) {
                            continue;
                        }
                        match &mut buff {
                            conditions::Buff::Sanctuary { dc: x } | conditions::Buff::Falters { dc: x, .. } | conditions::Buff::Disguised { dc: x } => *x = dc,
                            conditions::Buff::Bond { mark } | conditions::Buff::Compelled { mark, .. } | conditions::Buff::Commanded { mark, .. } | conditions::Buff::AttacksOn { mark } => *mark = self.who_tag(caster),
                            _ => {}
                        }
                        if let conditions::Buff::CheckAdvantage { ability: a @ None } = &mut buff {
                            let s = self.who_abilities(t);
                            *a = Ability::ALL.into_iter().max_by_key(|x| s.score(*x));
                        }
                        if matches!(buff, conditions::Buff::Bond { .. }) {
                            self.end_bonds_cast_again(t, &source);
                        }
                        let turns_of = if until.on_target() { self.who_tag(t) } else { String::new() };
                        if let Some(l) = self.who_conditions_mut(t) {
                            conditions::apply_counted(l, &ConditionSpec::boon(buff, until.secs(if *rounds > 0 { *rounds } else { d.duration_rounds })), &source, &turns_of);
                        }
                    }
                    SpellPart::Dispel => self.dispel_on(caster, t, slot),
                    // (A boon of the caster's aimed at this target: Hunter's Mark, True Strike.)
                    SpellPart::Mark { buff } => {
                        if tested && !landed {
                            continue;
                        }
                        let tag = self.who_tag(t);
                        let mut buff = buff.clone();
                        if let conditions::Buff::HitDamage { mark, .. } | conditions::Buff::NextAttack { mark } | conditions::Buff::Interposed { mark } | conditions::Buff::Quarry { mark } = &mut buff {
                            *mark = tag;
                        }
                        if let Some(l) = self.who_conditions_mut(caster) {
                            conditions::apply_buff(l, buff, secs, &source);
                        }
                        self.fight_log(format!("{tname}: {}", crate::lang::tr(&d.name)));
                    }
                    SpellPart::Shape { max_cr, types, not } => {
                        if !save_text.is_empty() && damage.is_none() {
                            self.fight_log(format!("{tname}: {save_text}"));
                        }
                        if tested && !landed && !willing {
                            continue;
                        }
                        let secs = if d.duration_rounds == 0 { 0.0 } else { secs };
                        self.spell_shape(caster, t, super::super::shapes::Forms { max_cr, types, not: *not }, &source, secs);
                    }
                    // (Forced movement: Thunderwave's push, Telekinesis.)
                    SpellPart::Push { feet, toward, per_mod } => {
                        let feet = &(*feet + per_mod * self.spell_mod(caster).max(0) as u32);
                        if !save_text.is_empty() && damage.is_none() {
                            self.fight_log(format!("{tname}: {save_text}"));
                            save_text.clear();
                        }
                        if (tested && !landed) || !self.push_fits(t) {
                            continue;
                        }
                        // (Over a chasm's edge: the save against the spell's DC.)
                        let dc = self.spell_dc(caster);
                        let n = self.force_move(t, origin, (*feet / 5) as i32, *toward, crate::runtime::chasms::Edge::Dc(dc));
                        if n > 0 {
                            let how = crate::lang::tr_ui(if *toward { "pulled" } else { "pushed" });
                            self.fight_log(format!("{tname}: {how} {}", crate::lang::feet((n * 5) as f32)));
                        }
                    }
                    SpellPart::LowerMaxHp { loss } => {
                        if (tested && !landed && !(saved && loss.on_save)) || self.resolving.smite_rest {
                            continue;
                        }
                        self.lose_max_hp(t, loss, &taken, false, &crate::lang::tr(&d.name));
                    }
                    // (Power Word Kill: no save of its own; a failed one when the spell has one, Divine Word.)
                    SpellPart::Kill { hp, falls } => {
                        if tested && !landed {
                            continue;
                        }
                        let now = self.who_hp(t).0;
                        if now <= *hp as i32 {
                            let saved_text = if save_text.is_empty() || damage.is_some() { String::new() } else { format!("{save_text}, ") };
                            self.fight_log(format!("{tname}: {saved_text}{now} {}", crate::lang::tr_ui("HP")));
                            // (Death Glare: down to 0 hit points, where the rest of it does nothing more.)
                            if *falls {
                                self.loses_hp(t, now, &[]);
                                gate = false;
                            } else {
                                self.dies(t);
                            }
                        }
                    }
                    // (Imprisonment: gone for good, no minute of concentration first.)
                    SpellPart::NoReturn { types, at_once: true } => {
                        if !save_text.is_empty() && damage.is_none() {
                            self.fight_log(format!("{tname}: {save_text}"));
                            save_text.clear();
                        }
                        if (tested && !landed) || !(types.is_empty() || crate::skills::type_matches(&self.who_kind(t), types)) {
                            continue;
                        }
                        self.gone_for_good(t, "doesn't come back");
                    }
                    _ => {}
                }
            }
            self.resolving.dealt += taken.iter().map(|x| x.0).sum::<i32>();
            // (Hold Person: the save again at the end of each of its turns; Searing Smite's burning at the start.)
            let alive = !self.fight.as_ref().and_then(|c| c.fighter(t)).is_some_and(|f| f.out);
            // (Sleep, Hypnotic Pattern: over when it is hurt, or an ally shakes it out of it.)
            if let Some((hurt, shaken, giver, allies, acts)) = d.parts.iter().find_map(|p| if let SpellPart::Ends { hurt, shaken, by_caster, allies_hurt, acts } = p { Some((*hurt, *shaken, *by_caster, *allies_hurt, *acts)) } else { None }).filter(|_| landed || hit) {
                let l = self.who_conditions_mut(t).into_iter().flatten().filter(|a| a.source == source);
                l.for_each(|a| (a.hurt_ends, a.shaken, a.hurt_by_giver, a.ally_hurt_ends, a.act_ends) = (hurt, shaken, giver, allies, acts));
            }
            // (Acid Arrow, Vitriolic Sphere: more of it at the end of the target's next turn.)
            if let Some((by, ty)) = d.parts.iter().find_map(|p| if let SpellPart::Later { by_level, damage_type } = p { Some((by_level, *damage_type)) } else { None }).filter(|_| alive && hit) {
                if let Some(dice) = dice_of(self, by) {
                    self.damage_later(t, &source, dice, ty.or(damage.as_ref().and_then(|x| x.1)));
                }
            }
            if attack.is_none() && !weapon && taken.iter().any(|x| x.0 > 0) {
                hurt.push(t);
            }
            // (A vampire's Bite: the creature regains what the target took of that damage.)
            if let Some(types) = self.resolving.action.as_ref().map(|a| a.drains.clone()).filter(|t| !t.is_empty()) {
                self.regains_taken(caster, &types, &taken);
            }
            // (Whoever saved is immune to it: a ghost's Horrific Visage.)
            if let Some(a) = self.resolving.action.clone().filter(|_| saved && save.is_some()) {
                self.saved_against(caster, &a, t);
            }
            // (A rust monster's Antennae.)
            if hit && alive && self.resolving.action.as_ref().is_some_and(|a| a.rusts) {
                if !save_text.is_empty() {
                    self.fight_log(format!("{tname}: {save_text}"));
                }
                self.rust_eats(t);
            }
            // (A creature swallows whom it took, `swallow.rs`: the action's conditions come with it.)
            if let Some(a) = self.resolving.action.clone().filter(|a| alive && a.swallow.is_some()) {
                if !save_text.is_empty() && damage.is_none() {
                    self.fight_log(format!("{tname}: {save_text}"));
                }
                if hit && self.effect_fits(t) {
                    self.swallow(caster, t, &a);
                }
            }
            // (A stat block's save action: its condition and what comes with it.)
            if let Some(a) = self.resolving.action.clone().filter(|a| alive && a.swallow.is_none() && (a.condition.is_some() || a.after.buff.is_some() || !a.after.buffs.is_empty())) {
                let text = if save_text.is_empty() || damage.is_some() { String::new() } else { save_text.clone() };
                let laid = hit && self.effect_fits(t) && self.lay_effect(caster, t, &super::features::Laid { condition: a.condition, rounds: a.rounds, until: a.until, escape_dc: a.escape_dc, after: &a.after, save: Some(a.save), dc: a.dc, source: &format!("{}{}", conditions::ACTION, a.name), missed_by });
                if laid {
                    self.fight_log(format!("{tname}: {text}{}{}", if text.is_empty() { "" } else { ", " }, a.condition.map_or_else(|| crate::lang::tr(&a.name), |c| crate::lang::tr_ui(c.name()).into_owned())));
                } else if !text.is_empty() {
                    self.fight_log(format!("{tname}: {text}"));
                }
            }
            if let (Some((ability, then, dmg, of, start, kept, hurt, no_turns)), true, true) = (repeat, repeats, alive) {
                if let Some(ability) = ability.or(save.map(|s| s.0)).or((!skill.is_empty()).then_some(Ability::Int)) {
                    let (dice, damage_type) = match (dmg, &repeat_dice, &damage) {
                        (true, Some((by, ty)), first) => (dice_of(self, by).unwrap_or_default(), ty.or(first.as_ref().and_then(|x| x.1))),
                        (true, None, Some((by, ty))) => (dice_of(self, by).unwrap_or_default(), *ty),
                        _ => (String::new(), None),
                    };
                    let dc = if own_dc > 0 { own_dc } else { dc };
                    let rep = conditions::RepeatSave { ability: ability.id().to_string(), skill: skill.clone(), dc, then, dice, damage_type, of, start, kept, hurt, no_turns, no_save, ..Default::default() };
                    let wake = format!("{}{source}", crate::runtime::poisons::WAKE_ON_HIT);
                    if let Some(l) = self.who_conditions_mut(t) {
                        let mut held = false;
                        for a in l.iter_mut().filter(|a| a.source == source || a.source == wake) {
                            a.repeat = Some(rep.clone());
                            held = true;
                        }
                        // (Nothing of the spell on it to hold the repeat: the spell's own mark.)
                        if !held {
                            conditions::apply_buff(l, conditions::Buff::Lingers, LastsUntil::SourceEnd.secs(d.duration_rounds), &source);
                            if let Some(a) = l.iter_mut().rev().find(|a| a.source == source) {
                                a.repeat = Some(rep);
                            }
                        }
                    }
                }
            }
        }
        self.shown.hold = outer;
        // (A wall that can be broken: by the spell too.)
        if let (Some(p), false) = (point, weapon) {
            self.spell_on_walls(caster, d, (slot, lvl), &targets, p, &shared);
        }
        // (What can burn there: a barrel in a Fireball, the crate a Fire Bolt is aimed at.)
        self.spell_on_objects(caster, d, lvl, &targets, point, &shared);
        // (SRD 5.2.1, Hellish Rebuke: "in response to taking damage from a creature", its spell or breath as well as its blow.)
        if self.fight.is_some() {
            for t in hurt {
                self.hurt_reaction(caster, t);
            }
        }
        if again {
            return;
        }
        if !rested.is_empty() {
            self.short_rest_by_spell(rested);
        }
        // Parts that act once, not per target.
        for part in &d.parts {
            match part {
                // (A boon on the caster alone: Detect Magic's senses, whoever else the area reached.)
                SpellPart::Buff { buff, on_caster: true, until, rounds, .. } => {
                    let mut buff = buff.clone();
                    if let conditions::Buff::Compelled { mark, .. } | conditions::Buff::Bond { mark } = &mut buff {
                        *mark = self.who_tag(caster);
                    }
                    if let Some(l) = self.who_conditions_mut(caster) {
                        conditions::apply_buff(l, buff, until.secs(if *rounds > 0 { *rounds } else { d.duration_rounds }), &source);
                    }
                }
                SpellPart::Light { radius } => {
                    let secs = if d.duration_rounds == 0 { 3600.0 } else { d.duration_rounds as f32 * conditions::ROUND };
                    // (The hero's, or a party member's: carried where it goes, 0.44.)
                    if self.in_party(caster) {
                        self.carried_light_for(caster, *radius, secs, crate::events::spell_light_color(), false);
                    } else {
                        let p = self.who_pos(caster);
                        self.light_at(p, *radius, secs, crate::events::spell_light_color(), false);
                    }
                }
                SpellPart::Unlock => self.knock(),
                SpellPart::Teleport => self.teleport(caster, d, point),
                SpellPart::Revive { within_hours, full, without_body } => self.revive_spell(caster, *within_hours, *full, *without_body, point),
                SpellPart::RevealTraps => {
                    let n = self.reveal_traps(d.range.tiles().max(1));
                    let line = format!("{}: {n}", crate::lang::tr_ui("Traps found"));
                    if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
                }
                SpellPart::Dispel => {
                    if let Some(p) = point {
                        self.dispel_areas_at(caster, p, slot);
                    }
                }
                SpellPart::Lasting { effect } => self.start_area(caster, d, slot, point, effect, spell_secs(d)),
                SpellPart::HpPool { by_level, condition } => {
                    let pool = dice_of(self, by_level).map_or(0, |x| roll(&x));
                    self.hp_pool(caster, &targets, pool, *condition, LastsUntil::SourceEnd.secs(d.duration_rounds), &source);
                }
                // (The caster may use it again on later turns: its mark, gone with the spell.)
                SpellPart::Again { when_down, .. } => {
                    let (mode, waits) = if *when_down { (self.resolving.mode, true) } else { (0, false) };
                    if let Some(l) = self.who_conditions_mut(caster) {
                        conditions::apply_buff(l, conditions::Buff::Again { spell: d.id.clone(), slot, mode, waits }, secs, &source);
                    }
                }
                SpellPart::Reassert { count, per_slot } => {
                    let hours = self.project.db.spell(&d.id).map_or(0, |s| s.obeyed_hours());
                    let n = self.reassert(&source, (count + per_slot * slot.saturating_sub(d.level)) as usize, hours);
                    let line = format!("{}: {}", crate::lang::tr(&d.name), crate::lang::tr_ui("{} obey for {} more hours").replacen("{}", &n.to_string(), 1).replacen("{}", &hours.to_string(), 1));
                    if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
                }
                SpellPart::Summon { creature, count, scale, hours } => {
                    let secs = if *hours > 0 { *hours as f32 * 3600.0 } else if d.duration_rounds == 0 { 0.0 } else { spell_secs(d) };
                    let source = self.spell_source(caster, d);
                    let at = point.unwrap_or_else(|| self.who_tile(caster));
                    // (A spirit whose numbers grow with the slot: its stat block as cast, the caster's attack and DC.)
                    let (count, block) = match scale {
                        Some(sc) => {
                            let n = sc.count(*count, d.level, slot, self.spell_mod(caster));
                            let block = self.project.db.character(creature).and_then(|c| c.stats.clone()).map(|mut b| {
                                sc.apply(&mut b, d.level, slot, self.spell_attack_bonus(caster), dc);
                                b
                            });
                            (n, block)
                        }
                        None => (*count, None),
                    };
                    self.summon(caster, at, creature, count, &source, secs, block);
                }
                // (Ice Knife: hit or miss, the shard bursts around its target.)
                SpellPart::Burst { ability, feet, by_level, damage_type, half } => {
                    let at = targets.first().map(|t| self.who_tile(*t)).or(point).unwrap_or_else(|| self.who_tile(caster));
                    let n = (*feet / 5).max(1) as i32;
                    let caught: Vec<Who> = match &self.fight {
                        Some(c) => c.order.iter().filter(|f| !f.out).map(|f| f.who).filter(|w| self.who_space(*w).iter().any(|p| p.0.abs_diff(at.0).max(p.1.abs_diff(at.1)) as i32 <= n) && !self.parted(caster, *w)).collect(),
                        None => targets.clone(),
                    };
                    let full = dice_of(self, by_level).map_or(0, |x| roll(&x));
                    self.shown.hold = bolt.or(outer);
                    for w in caught {
                        self.forces_save(caster, w);
                        if self.warded_from(caster, w, slot.max(d.level)).is_some() {
                            continue;
                        }
                        let rec = self.who_check(w, ability.id(), dc, true);
                        let ok = rec.as_ref().is_some_and(|r| r.success == Some(true));
                        let dealt = if ok { if *half { full / 2 } else { 0 } } else { full };
                        let tname = self.who_name(w);
                        let text = format!("{} {}/{dc} {}", ability.shown(), rec.as_ref().map_or(0, |r| r.total), crate::lang::tr_ui(if ok { "saved" } else { "failed" }));
                        self.damage_said(format!("{tname}: {text}, "), w, dealt, *damage_type, Some(caster));
                    }
                    self.shown.hold = outer;
                }
                SpellPart::ExtraTurns { dice } => self.extra_turns(caster, dice),
                // (In a fight the maintainer's rule, 2026-12-17: a square of this map within the spell's range.)
                SpellPart::Travel { mark: false, .. } if self.fight.is_some() => self.teleport(caster, d, point),
                SpellPart::Travel { places, mark, marked } => self.spell_travel(caster, d, places, *mark, *marked),
                SpellPart::Script { function } => {
                    // (Its caster set it off: `give_item()` fills their bag, `check()` is theirs.)
                    let ctx = crate::events::runner::ActionCtx { subject: Some(self.subject_who(caster)), ..Default::default() };
                    self.sync_script_player();
                    self.enter_subject(&ctx);
                    let t = point.unwrap_or_else(|| self.who_tile(targets.first().copied().unwrap_or(caster)));
                    let key = self.who_key(caster);
                    let args = vec![rhai::Dynamic::from(key), rhai::Dynamic::from(t.0 as f64 + 0.5), rhai::Dynamic::from(t.1 as f64 + 0.5), rhai::Dynamic::from(slot as i64)];
                    let actions = self.scripts.call_args(&mut self.world, function, args, None);
                    self.events.runner.push(&actions, &ctx);
                }
                _ => {}
            }
        }
    }

    /// Whether `who`'s spell `d` holds `t` with a condition it gave (Arcane Hand's Grasping Hand).
    pub(in crate::runtime) fn holds_with(&self, who: Who, d: &SpellDef, t: Who) -> bool {
        let source = self.spell_source(who, d);
        self.who_conditions(t).iter().any(|a| a.condition.is_some() && a.source == source)
    }

    /// Everything the spell of `source` gave anyone is over, but that it can be used again (Arcane Hand doing something else).
    fn lets_go(&mut self, source: &str) {
        let Some(c) = &self.fight else { return };
        for w in c.order.iter().map(|f| f.who).collect::<Vec<_>>() {
            if let Some(l) = self.who_conditions_mut(w) {
                l.retain(|a| a.source != source || matches!(a.buff, Some(conditions::Buff::Again { .. })));
            }
        }
    }

    /// `t` takes `dice` of damage from the spell of `source` at the end of its next turn (`SpellPart::Later`), or with what it is to
    /// take then already.
    fn damage_later(&mut self, t: Who, source: &str, dice: String, damage_type: Option<crate::srd::DamageType>) {
        // (On its own turn, a readied arrow: at the end of the next one, not of this.)
        let own = self.fight.as_ref().is_some_and(|c| c.current().who == t) as u32;
        let name = crate::lang::tr(&self.source_name(source));
        let tag = self.who_tag(t);
        let Some(l) = self.who_conditions_mut(t) else { return };
        if let Some(r) = l.iter_mut().filter(|a| a.source == source).find_map(|a| a.repeat.as_mut()).filter(|r| r.once) {
            r.dice = format!("{}+{dice}", r.dice);
            return;
        }
        conditions::apply_counted(l, &ConditionSpec::boon(conditions::Buff::Lingers, 3.0 * conditions::ROUND), source, &tag);
        if let Some(a) = l.iter_mut().rev().find(|a| a.source == source) {
            a.repeat = Some(conditions::RepeatSave { dice: dice.clone(), damage_type, no_save: true, once: true, failed: own, ..Default::default() });
        }
        let line = format!("{}: {name}, {} {}", self.who_name(t), crate::lang::dice(&dice), crate::lang::tr_ui("at the end of its next turn"));
        if self.fight.is_some() {
            self.fight_log(line);
        }
    }

    /// The orb of `spec` hit `first` (`SpellPart::Leaps`: Chromatic Orb): whenever two of its dice show the same number it leaps to
    /// the nearest foe within `feet` of the one it hit, nobody twice, at most `left` times: a new attack roll, new damage.
    fn leaps_on(&mut self, caster: Who, first: Who, d: &SpellDef, spec: &AttackSpec, feet: u32, left: u32) {
        let (mut hit, mut at) = (vec![first], first);
        for _ in 0..left {
            let mut faces = std::mem::take(&mut self.resolving.faces);
            faces.sort_unstable();
            if !faces.windows(2).any(|w| w[0] == w[1]) {
                return;
            }
            let near = (feet / 5) as i32;
            let next = self.fight.as_ref().and_then(|c| c.order.iter().filter(|f| !f.out && !f.down && !hit.contains(&f.who)).map(|f| f.who).filter(|w| !self.willing(caster, *w) && self.who_dist(at, *w) <= near && self.can_see(caster, *w)).min_by_key(|w| self.who_dist(at, *w)));
            let Some(next) = next else { return };
            let line = format!("{}: {} {}", spec.name, crate::lang::tr_ui("leaps to"), self.who_name(next));
            self.fight_log(line);
            // (From the one it hit, however far that is from the caster.)
            let far = HOP_ANYWHERE;
            let leap = AttackSpec { from: Some(at), range: far, long: far, ..spec.clone() };
            // (Its flight is seen: from there, once the orb has arrived.)
            let (shots, wait) = (self.effects.projectiles.len(), self.shots_land());
            let landed = self.make_attack(caster, next, &leap);
            let impact = crate::runtime::combat::Impact { sprite: Self::impact_sprite(d), at: self.who_pos(next) };
            self.leap_shots(shots, wait, impact);
            if !landed {
                return;
            }
            hit.push(next);
            at = next;
        }
    }

    /// The slot level spell `id` is used again with by `who` (`SpellPart::Again`: its mark while
    /// the spell lasts), None = it can't be.
    pub(in crate::runtime) fn again_slot(&self, who: Who, id: &str) -> Option<u32> {
        let fell = |source: &str| self.fight.as_ref().is_some_and(|c| c.turn.fell.iter().any(|s| s == source));
        self.who_conditions(who).iter().find_map(|a| match &a.buff {
            Some(conditions::Buff::Again { spell, slot, waits: false, .. }) if spell == id && !fell(&a.source) => Some(*slot),
            _ => None,
        })
    }

    /// The way spell `id` of `who`'s was cast in, when it goes over to a new creature in the same one (Hex); None = it is chosen anew.
    pub(in crate::runtime) fn again_mode(&self, who: Who, id: &str) -> Option<usize> {
        self.project.db.spell(id).filter(|d| d.moves_when_down())?;
        self.again_slot(who, id)?;
        conditions::buffs(self.who_conditions(who)).find_map(|b| if let conditions::Buff::Again { spell, mode, .. } = b { (spell == id).then_some(*mode) } else { None })
    }

    /// `fallen` dropped to 0 hit points: the spells marking it that then go over to another creature (`SpellPart::Again`'s
    /// `when_down`: Hex) may, on a later turn (Hunter's Mark at once).
    pub(super) fn frees_the_curse(&mut self, fallen: Who) {
        let tag = self.who_tag(fallen);
        let Some(c) = &self.fight else { return };
        for w in c.order.iter().map(|f| f.who).collect::<Vec<_>>() {
            let marks: Vec<String> = self.who_conditions(w).iter().filter(|a| matches!(&a.buff, Some(conditions::Buff::HitDamage { mark, .. }) if *mark == tag)).map(|a| a.source.clone()).collect();
            if marks.is_empty() {
                continue;
            }
            let mut free = Vec::new();
            for a in self.who_conditions_mut(w).into_iter().flatten().filter(|a| marks.contains(&a.source)) {
                if let Some(conditions::Buff::Again { waits, .. }) = &mut a.buff {
                    if std::mem::take(waits) {
                        free.push(a.source.clone());
                    }
                }
            }
            // (Hunter's Mark: this turn already.)
            let at_once = |s: &String| self.project.db.spell(s.split('@').next().unwrap_or("")).is_some_and(|d| d.parts.iter().any(|p| matches!(p, SpellPart::Again { same_turn: true, .. })));
            free.retain(|s| !at_once(s));
            if let Some(c) = &mut self.fight {
                c.turn.fell.extend(free);
            }
        }
    }

    /// `caster`'s spell `d` leaves the one that fell and lies on `targets`, for the time it had left (Hex).
    fn curse_goes_over(&mut self, caster: Who, d: &SpellDef, slot: u32, targets: &[Who], point: TilePos) {
        let source = self.spell_source(caster, d);
        let left = self.who_conditions(caster).iter().find(|a| a.source == source && matches!(a.buff, Some(conditions::Buff::Again { .. }))).and_then(|a| a.remaining);
        self.lets_go(&source);
        self.spell_on(caster, d, slot, targets, Some(point), true);
        for w in targets.iter().copied().chain([caster]) {
            for a in self.who_conditions_mut(w).into_iter().flatten().filter(|a| a.source == source) {
                if let (Some(r), Some(left)) = (&mut a.remaining, left) {
                    *r = r.min(left);
                }
                if let Some(conditions::Buff::Again { waits, .. }) = &mut a.buff {
                    *waits = true;
                }
            }
        }
    }

    /// Whether `who` doesn't sleep (SRD 5.2.1, *Sleep*: an elf's Fey Ancestry, immunity to
    /// exhaustion or to being unconscious).
    pub(super) fn sleepless(&self, who: Who) -> bool {
        self.who_block(who).is_some_and(|b| b.immune_to(Condition::Exhaustion) || b.immune_to(Condition::Unconscious)) || self.who_traits(who).is_some_and(|tr| tr.riders.contains(&crate::classes::FeatureEffect::NoMagicSleep))
    }

    /// True Strike (`SpellPart::WeaponAttack`): `caster` attacks `t` with its weapon, its
    /// spellcasting ability for the attack and damage, the spell's damage parts added to the hit.
    /// True when it hits.
    fn spell_weapon_attack(&mut self, caster: Who, t: Who, d: &SpellDef, lvl: u32) -> bool {
        let Some(mut spec) = self.attack_specs(caster).into_iter().next() else { return false };
        if let Some(a) = spec.ability {
            let delta = self.spell_mod(caster) - self.who_mod(caster, a);
            if delta != 0 {
                spec.bonus += delta;
                spec.dice = format!("{}{delta:+}", spec.dice);
            }
        }
        for p in &d.parts {
            if let SpellPart::Damage { by_level, damage_type } = p {
                let Some(x) = crate::skills::dice_at(by_level, lvl).map(|x| self.spell_dice(caster, x)) else { continue };
                if crate::srd::Expr::parse(&x).is_ok_and(|e| e.range(&crate::srd::dice::NoMods).1 > 0) {
                    spec.extra.push(crate::srd::DamagePart { dice: x, damage_type: damage_type.or(spec.damage_type), ..Default::default() });
                }
            }
        }
        spec.name = crate::lang::tr(&d.name);
        self.make_attack(caster, t, &spec)
    }

    /// A turn of `whose` in a fight begins: what anyone in the fight has from its spells, features and actions, or counts on
    /// its turns (`ActiveCondition::turns_of`), has a round less, and what has run out ends. (`end`: the turn is over; what
    /// has less than a round left lasted through it.) What nobody in the fight counts loses its time on the turns of
    /// whoever has it (`begin_turn`).
    pub(super) fn rounds_run(&mut self, whose: Who, end: bool) {
        const EPS: f32 = 1e-3;
        let Some(c) = &self.fight else { return };
        for who in c.order.iter().map(|f| f.who).collect::<Vec<_>>() {
            let mut counted: Vec<bool> = Vec::new();
            for a in self.who_conditions(who) {
                counted.push(match self.counter_in_fight(a) {
                    Some(w) => w == whose,
                    None => end && who == whose && a.counter().is_some(),
                });
            }
            if !counted.contains(&true) {
                continue;
            }
            let Some(list) = self.who_conditions_mut(who) else { continue };
            let mut counted = counted.into_iter();
            list.retain_mut(|a| match (&mut a.remaining, counted.next()) {
                (Some(r), Some(true)) => {
                    if !end {
                        *r -= conditions::ROUND;
                    }
                    *r > if end { conditions::ROUND - EPS } else { EPS }
                }
                _ => true,
            });
        }
    }

    /// Whose turns count the rounds of `a` when that one is in the fight (dead or alive); None: those of whoever has it.
    pub(super) fn counter_in_fight(&self, a: &conditions::ActiveCondition) -> Option<Who> {
        self.fighter_of_tag(a.counter()?)
    }

    fn fighter_of_tag(&self, tag: &str) -> Option<Who> {
        self.fight.as_ref()?.order.iter().map(|f| f.who).find(|w| self.who_tag(*w) == tag)
    }

    /// The caster of the spell `source` names (`bless@130`) when it is in the fight: its turns count the spell's rounds, not
    /// those of whoever has the effect.
    pub(in crate::runtime) fn caster_in_fight(&self, source: &str) -> Option<Who> {
        self.fighter_of_tag(conditions::caster_tag(source)?)
    }

    /// The end of `who`'s turn in a fight: the spells' saves it repeats (`SpellPart::Repeat`): a
    /// success ends the spell on it; a failure turns its conditions into the next one (Sleep) or
    /// deals the damage again (Phantasmal Killer).
    pub(super) fn repeat_saves(&mut self, who: Who) {
        self.repeat_saves_at(who, SaveWhen::TurnEnd);
    }

    /// The start of `who`'s turn in a fight: the spells that burn it then (`SpellPart::Repeat` with `start`,
    /// Searing Smite): their damage, then the save that ends them.
    pub(super) fn repeat_starts(&mut self, who: Who) {
        self.repeat_saves_at(who, SaveWhen::TurnStart);
    }

    /// `who` was hurt: the saves it makes again then (an aboleth's Dominate Mind).
    pub(super) fn repeat_when_hurt(&mut self, who: Who) {
        self.repeat_saves_at(who, SaveWhen::Hurt);
    }

    /// `who` has finished a long rest: the saves it makes again then (`RepeatSave::rest`: an otyugh's bite); a success ends
    /// what they are for.
    pub(in crate::runtime) fn rest_saves(&mut self, who: Who) {
        let due: Vec<(String, conditions::RepeatSave)> = self.who_conditions(who).iter().filter_map(|a| Some((a.source.clone(), a.repeat.clone().filter(|r| r.rest)?))).collect();
        for (source, r) in due {
            self.resolving.poison_save = conditions::has(self.who_conditions(who), Condition::Poisoned);
            let ok = self.who_check(who, &r.ability, r.dc, true).is_some_and(|x| x.success == Some(true));
            self.resolving.poison_save = false;
            if ok {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::remove_source(l, &source);
                }
            } else if !r.max_hp_dice.is_empty() {
                self.max_hp_taken(who, &source, &r.max_hp_dice);
            }
        }
    }

    /// A failed save after a long rest: `dice` off `who`'s hit point maximum for as long as what `source` gave lasts (SRD 5.2.1,
    /// *Otyugh*); a maximum of 0 is death (*Hit Point Maximum of 0*).
    fn max_hp_taken(&mut self, who: Who, source: &str, dice: &str) {
        let lost = super::roll_damage(dice, false);
        let dies = self.who_max_hp(who) <= lost;
        for r in self.who_conditions_mut(who).into_iter().flatten().filter(|a| a.source == source).filter_map(|a| a.repeat.as_mut()).filter(|r| r.rest).take(1) {
            r.max_hp_lost += lost;
        }
        let what = self.source_name(source);
        self.says_weakened(who, &what, lost);
        self.keep_hp_within_max();
        if dies {
            self.max_hp_gone(who);
        }
    }

    /// The saves `who` makes again now.
    fn repeat_saves_at(&mut self, who: Who, when: SaveWhen) {
        let start = when == SaveWhen::TurnStart;
        let wake = crate::runtime::poisons::WAKE_ON_HIT;
        let mut list: Vec<(String, conditions::RepeatSave)> = self.who_conditions(who).iter().filter_map(|a| a.repeat.clone().filter(|r| if when == SaveWhen::Hurt { r.hurt } else { !r.no_turns && r.start == start }).map(|r| (a.source.trim_start_matches(wake).to_string(), r))).collect();
        // (One save a source, whatever stands between its conditions.)
        let mut seen: Vec<String> = Vec::new();
        list.retain(|x| !seen.contains(&x.0) && {
            seen.push(x.0.clone());
            true
        });
        let name = self.who_name(who);
        for (source, mut r) in list {
            // (Acid Arrow's later damage, its bearer's own turn still going when it was hit: the next one's end.)
            if r.once && r.failed > 0 {
                r.failed = 0;
                self.who_conditions_mut(who).into_iter().flatten().filter(|a| a.source == source).for_each(|a| a.repeat = Some(r.clone()));
                continue;
            }
            if !self.who_conditions(who).iter().any(|a| a.repeat.is_some() && a.source.trim_start_matches(wake) == source) {
                continue;
            }
            // (A class feature's, Intimidating Presence: `act:NAME@who`, a stat block's `action:NAME@who`: no magic.)
            let plain = source.starts_with("act:") || source.starts_with(conditions::ACTION);
            let spell = self.source_name(&source);
            let by = source.split_once('@').and_then(|(_, b)| self.who_of_tag(b));
            // (At the start of its turn: the damage first, then the save.)
            if start && !r.dice.is_empty() {
                let n = crate::srd::Expr::parse(&r.dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
                self.damage_said(format!("{name}: {spell} "), who, n, r.damage_type, by);
                if self.fight.as_ref().and_then(|c| c.fighter(who)).is_none_or(|f| f.out || f.down) {
                    continue;
                }
            }
            // (Ensnaring Strike: it hurts, and only breaking free ends it.)
            if r.no_save {
                if !start && !r.dice.is_empty() {
                    let n = crate::srd::Expr::parse(&r.dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
                    self.damage_said(format!("{name}: {spell} "), who, n, r.damage_type, by);
                }
                if let Some(l) = self.who_conditions_mut(who).filter(|_| r.once) {
                    conditions::remove_source(l, &source);
                }
                continue;
            }
            // (No magic: only what can't become it is safe from a dragon's Sleep Breath.)
            let ok = if r.then.is_some_and(|c| self.immune_to_condition(who, c)) || (!plain && r.then == Some(Condition::Unconscious) && self.sleepless(who)) {
                true
            } else {
                self.resolving.magic_save = !plain;
                let rec = if r.skill.is_empty() { self.who_check(who, &r.ability, r.dc, true) } else { self.who_check(who, &r.skill, r.dc, false) };
                self.resolving.magic_save = false;
                rec.is_some_and(|x| x.success == Some(true))
            };
            let woken = format!("{wake}{source}");
            // (Flesh to Stone: three saves made or three failed, in any order, decide.)
            if r.of > 1 {
                let (made, failed) = (r.made + ok as u32, r.failed + !ok as u32);
                if made.max(failed) < r.of {
                    for a in self.who_conditions_mut(who).into_iter().flatten().filter(|a| a.source == source || a.source == woken) {
                        if let Some(x) = &mut a.repeat {
                            (x.made, x.failed) = (made, failed);
                        }
                    }
                    self.fight_log(format!("{name}: {spell} {} ({made} {}, {failed} {})", crate::lang::tr_ui("holds"), crate::lang::tr_ui("saved"), crate::lang::tr_ui("failed")));
                    continue;
                }
            }
            // (Contagion's third failure: no more saves.)
            if r.of > 1 && !ok && r.then.is_none() {
                self.who_conditions_mut(who).into_iter().flatten().filter(|a| a.source == source || a.source == woken).for_each(|a| a.repeat = None);
            }
            if ok {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::remove_source(l, &source);
                    conditions::remove_source(l, &woken);
                }
                self.fight_log(format!("{name}: {spell} {}", crate::lang::tr_ui("ends")));
                continue;
            }
            if let Some(next) = r.then {
                let old = self.who_conditions(who).iter().filter(|a| a.condition.is_some() && (a.source == source || a.source == woken));
                // (Without an end, a gorgon's stone: neither has what it turns into.)
                let endless = old.clone().any(|a| a.remaining.is_none());
                let secs = if endless || r.kept { 0.0 } else if r.then_secs > 0.0 { r.then_secs } else { old.clone().filter_map(|a| a.remaining).fold(conditions::ROUND, f32::max) };
                let (turns_of, hurt_ends, lasts_while, shaken) = old.clone().next().map_or(Default::default(), |a| (a.turns_of.clone(), a.hurt_ends, a.lasts_while, a.shaken));
                let src = if next == Condition::Unconscious { woken.clone() } else { source.clone() };
                let tag = by.map(|b| self.who_tag(b)).unwrap_or_default();
                if let Some(l) = self.who_conditions_mut(who) {
                    l.retain(|a| !((a.source == source || a.source == woken) && a.condition.is_some()));
                    conditions::apply_counted(l, &ConditionSpec::new(next, secs), &src, &turns_of);
                    conditions::set_origin(l, next, &tag, 0);
                    if let Some(a) = l.iter_mut().find(|a| a.condition == Some(next) && a.source == src) {
                        (a.hurt_ends, a.lasts_while, a.shaken) = (hurt_ends, lasts_while, shaken);
                        // (Flesh to Stone: no more saves, but the mark of what stays when the spell has run its time.)
                        a.repeat = if r.kept { Some(conditions::RepeatSave { kept: true, no_turns: true, ..Default::default() }) } else { r.then_repeats.then(|| conditions::RepeatSave { then: None, then_repeats: false, ..r.clone() }) };
                    }
                }
                self.fight_log(format!("{name}: {}", crate::lang::tr_ui(next.name())));
            } else if !r.dice.is_empty() && !start {
                let n = crate::srd::Expr::parse(&r.dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
                self.damage_said(format!("{name}: {spell} "), who, n, r.damage_type, by);
            } else {
                self.fight_log(format!("{name}: {spell} {}", crate::lang::tr_ui("holds")));
            }
        }
    }

    /// Where a spell's effect comes from (cover is counted from there): the point of an area
    /// spread around a point (a Fireball's), else the caster.
    pub(in crate::runtime) fn spell_origin(&self, caster: Who, d: &SpellDef, point: Option<TilePos>) -> TilePos {
        match (d.area, point) {
            (Some(a), Some(p)) if d.range != SpellRange::Caster && matches!(a.shape, Shape::Sphere | Shape::Cylinder) => p,
            _ => self.who_tile(caster),
        }
    }

    /// Temporary hit points (the larger counts): the hero keeps them, a character in a fight.
    fn give_temp_hp(&mut self, who: Who, n: i32) {
        self.gain_temp_hp(who, n);
    }

    /// Knock: the lock the lock menu cast it on (`lockmenu.rs`), else the nearest locked door,
    /// chest or gate within two tiles of the hero opens.
    fn knock(&mut self) {
        let ts = self.ts();
        let p = self.player().pos;
        let locked = |i: &usize| self.loaded.entities[*i].active && self.active_lock(*i).is_some();
        let chosen = self.locks.knock_target.and_then(|uid| self.uid_index(uid)).filter(locked);
        let near = chosen.or_else(|| {
            (0..self.loaded.entities.len()).filter(locked).min_by(|a, b| {
                let (da, db) = (self.loaded.entities[*a].body.pos.distance(p), self.loaded.entities[*b].body.pos.distance(p));
                da.total_cmp(&db)
            })
        });
        match near.filter(|i| self.loaded.entities[*i].body.pos.distance(p) <= 2.5 * ts) {
            Some(i) => {
                let lock = self.active_lock(i).unwrap();
                self.audio.play(&self.project.config.sfx.unlock);
                self.apply_unlock(i, &lock.on_unlock);
                let uid = self.loaded.entities[i].uid;
                self.fire(crate::events::GameEvent::Unlock, crate::runtime::Source::Entity(uid));
            }
            None => self.ui.toast(crate::lang::tr_ui("Nothing locked nearby").into_owned()),
        }
    }

    /// What every damage brings with it, in a fight or not, whoever took it (`n`: after resistances; what temporary hit
    /// points took of it is damage too, SRD 5.2.1): a Warding Bond's caster takes the same, and who concentrates
    /// makes the save. Asked by all that deals damage: `combat_damage_parts`, `strike_entity`, `hurt_player_by`.
    pub(in crate::runtime) fn damage_taken(&mut self, who: Who, n: i32) {
        if n <= 0 || self.game_over.is_some() {
            return;
        }
        self.end_broken_bonds();
        self.share_bond(who, n);
        self.concentration_check(who, n);
    }

    /// Damage while concentrating: a CON save (DC 10 or half the damage) or the spell ends; at 0 hit points it ends
    /// without one (unconscious or dead).
    fn concentration_check(&mut self, who: Who, damage: i32) {
        if self.concentration_of(who).is_none() {
            return;
        }
        let ok = self.who_hp(who).0 > 0 && self.who_check(who, "con", concentration_dc(damage), true).is_some_and(|r| r.success == Some(true));
        if !ok {
            let name = self.who_name(who);
            self.partys_note(who, format!("{name}: {}", crate::lang::tr_ui("loses concentration")));
            self.end_concentration(who);
        }
    }

    /// Says `line` about `who`: into the fight's log, outside a fight a message when it is the hero or a party member.
    fn partys_note(&mut self, who: Who, line: String) {
        if self.fight.is_some() {
            self.fight_log(line);
        } else if self.sheet(who).is_some() {
            self.ui.toast(line);
        }
    }

    /// A scroll read in a fight by `who` (the hero, or the party member whose turn the player plays, from its own bag):
    /// the spell aims like *Cast* (the action; no slot).
    pub(in crate::runtime) fn scroll_in_fight(&mut self, who: Who, spell: &str) -> Result<(), &'static str> {
        let Some(c) = &self.fight else { return Err("No fight") };
        if c.current().who != who || c.current().ai || c.turn.action {
            return Err("Action used");
        }
        if self.raging(who) {
            return Err("No spells while raging");
        }
        let level = self.project.db.spell(spell).map_or(1, |d| d.level);
        if let Some(c) = &mut self.fight {
            (c.scroll, c.item_cast) = (Some(spell.to_string()), None);
        }
        self.ask_mode(spell, level);
        Ok(())
    }

    /// The cursor aims spell `id` at slot level `slot`: on the caster for its own spells, the
    /// nearest ally for healing and buffs, the nearest foe otherwise.
    pub(super) fn aim_spell(&mut self, id: &str, slot: u32) {
        let Some(c) = &self.fight else { return };
        let me = c.current().clone();
        let here = self.who_tile(me.who);
        let d = self.project.db.spell(id).cloned();
        let again = slot == 0 && d.as_ref().is_some_and(|d| d.level > 0);
        let selfish = d.as_ref().is_some_and(|d| d.self_only() || (!again && !d.aims_at_tile() && d.again().is_some_and(|a| !a.1)));
        let friendly = d.as_ref().is_some_and(|d| d.heals() || (!d.offensive() && d.parts.iter().any(|p| matches!(p, SpellPart::Buff { .. } | SpellPart::TempHp { .. }))));
        let near = c.order.iter().filter(|f| !f.out && (friendly || f.who != me.who) && ((f.side == me.side) == friendly) && !self.parted(me.who, f.who)).map(|f| self.who_tile(f.who)).min_by_key(|t| t.0.abs_diff(here.0).max(t.1.abs_diff(here.1)));
        let Some(c) = self.fight.as_mut() else { return };
        c.aim = super::Aim::Cast(id.to_string(), slot);
        c.cursor = if selfish { here } else { near.unwrap_or(here) };
    }

    /// Confirm with a spell aimed: cast it at the cursor (a creature there, else the tile for an
    /// area or the caster's own spells).
    pub(super) fn confirm_spell(&mut self, id: &str, slot: u32) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let (cursor, me) = (c.cursor, c.current().who);
        let d = self.project.db.spell(id).cloned().ok_or("No such spell")?;
        let begins = slot > 0 && d.again().is_some_and(|a| !a.1);
        let at = if d.area.is_some() || d.self_only() || begins || ((d.aims_at_tile() || self.may_strike_wall(&d, cursor)) && self.who_at(cursor).is_none()) {
            CastAt::Tile(cursor)
        } else {
            CastAt::On(self.who_at(cursor).ok_or("No one there")?)
        };
        let scroll = self.fight.as_ref().and_then(|c| c.scroll.clone()).filter(|s| s == id);
        if let Some(r) = self.cast_item_spell(id, at) {
            return r;
        }
        self.cast_spell_in_fight(id, slot, at, scroll.is_some())?;
        if scroll.is_some() {
            self.use_up_scroll(me, id);
        }
        Ok(())
    }

    /// The scroll of spell `id` that `who` read is used up (from the hero's inventory, a party member's own bag) once
    /// the spell is cast.
    pub(in crate::runtime) fn use_up_scroll(&mut self, who: Who, id: &str) {
        let carried = self.bag_ids(who);
        if let Some(item) = self.project.db.items.iter().find(|i| i.teaches == id && i.consumable && carried.contains(&i.id)).map(|i| i.id.clone()) {
            self.bag_take(who, &item, 1);
        }
        if let Some(c) = &mut self.fight {
            c.scroll = None;
        }
    }

    /// A spell from an item picked in the Cast window (`Combat::item_cast`, when it is `id`): no
    /// slot (the action), the item's DC while it resolves, then its charges. None = not one.
    pub(super) fn cast_item_spell(&mut self, id: &str, at: CastAt) -> Option<Result<(), &'static str>> {
        let cast = self.fight.as_ref().and_then(|c| c.item_cast.clone()).filter(|c| c.spell.spell == id)?;
        let me = self.fight.as_ref()?.current().who;
        // (Hat of Many Spells: the check first; a failure spends the action and the slot, and a mishap happens.)
        if !cast.spell.check.is_empty() {
            let hands = self.utilizes_with_bonus(me);
            if !hands && self.fight.as_ref().is_some_and(|c| c.turn.action) {
                return Some(Err("Action used"));
            }
            if cast.spell.slot_cost && self.lowest_slot(me, cast.slot) != Some(cast.slot) {
                return Some(Err("No spell slot left"));
            }
            if !self.item_spell_check(me, &cast, Some(at)) {
                if let Some(c) = &mut self.fight {
                    *(if hands { &mut c.turn.bonus } else { &mut c.turn.action }) = true;
                    c.item_cast = None;
                }
                return Some(Ok(()));
            }
        }
        self.resolving.item = Some(cast.clone());
        let r = self.cast_spell_in_fight(id, cast.slot, at, true);
        self.resolving.item = None;
        if let Err(e) = r {
            return Some(Err(e));
        }
        if cast.spell.slot_cost {
            self.spend_slot(me, cast.slot);
        }
        if let Some(c) = &mut self.fight {
            c.item_cast = None;
        }
        Some(if cast.charges > 0 { self.spend_charges(me, &cast.item, cast.charges) } else { Ok(()) })
    }

    /// The line above the action bar while a spell is aimed: its name, slot, area, save or
    /// attack, and how many it hits under the cursor.
    pub(super) fn spell_aim_line(&self, id: &str, slot: u32) -> String {
        let Some(d) = self.project.db.spell(id).map(|d| d.clone().at_slot(slot)) else { return id.to_string() };
        let Some(c) = &self.fight else { return String::new() };
        let me = c.current().who;
        let mut s = crate::lang::tr(&d.name);
        if slot >= 1 {
            s += &format!("  {} {slot}", crate::lang::tr_ui("slot"));
        }
        if let Some(a) = d.area {
            s += &format!("  {}", a.label());
        }
        if let Some((ab, _)) = d.parts.iter().find_map(|p| if let SpellPart::Save { ability, half, .. } = p { Some((*ability, *half)) } else { None }) {
            s += &format!("  {} {} {}", ab.shown(), crate::lang::tr_ui("DC"), self.spell_dc(me));
        } else if d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. })) {
            s += &format!("  {:+}", self.spell_attack_bonus(me));
        }
        if c.scroll.as_deref() == Some(id) {
            s += &format!("  ({})", crate::lang::tr_ui("scroll"));
        }
        s
    }

    /// The tiles a spell aimed now would cover (the overlay).
    pub(super) fn aimed_area(&self) -> Vec<TilePos> {
        let Some(c) = &self.fight else { return Vec::new() };
        let me = c.current().who;
        let (id, slot) = match &c.aim {
            super::Aim::Cast(id, slot) => (id, *slot),
            // (A Breath Weapon's cone or line.)
            super::Aim::Feature(id) => return self.breath_tiles(me, id, c.cursor),
            _ => return Vec::new(),
        };
        let Some(d) = &self.project.db.spell(id).map(|d| d.clone().at_slot(slot)) else { return Vec::new() };
        let lasting = d.parts.iter().find_map(|p| if let SpellPart::Lasting { effect } = p { Some(effect) } else { None });
        match (d.area, lasting) {
            (Some(_), _) => self.area_tiles(me, d, c.cursor),
            // (A wall: its line across the aimed tile; one that stays round a point, Conjure Celestial's pillar.)
            (None, Some(e)) if e.wall => self.wall_line(me, c.cursor, (e.feet / 5).max(2) as i32),
            (None, Some(e)) if !e.follows && !e.cage && e.rolls == 0 && e.feet > 0 => self.circle_tiles(c.cursor, (e.feet / 5) as i32),
            _ => Vec::new(),
        }
    }

    /// A Bless / Bane die rolled for an attack roll (`attack`) or a saving throw: what the buffs
    /// add (negative for Bane).
    pub(in crate::runtime) fn buff_roll(&self, who: Who, attack: bool) -> i32 {
        let roll = |d: &str| crate::srd::Expr::parse(d).map(|e| e.roll(&crate::srd::dice::NoMods).total).unwrap_or(0) as i32;
        conditions::buffs(self.who_conditions(who))
            .map(|b| match b {
                conditions::Buff::AttackDie { dice, minus } if attack => roll(dice) * if *minus { -1 } else { 1 },
                conditions::Buff::SaveDie { dice, minus } if !attack => roll(dice) * if *minus { -1 } else { 1 },
                conditions::Buff::Bond { .. } if !attack => 1,
                _ => 0,
            })
            .sum()
    }

    /// Armor class with the buffs: Shield of Faith's and Shield's bonus, Mage Armor's base + DEX
    /// (unarmored), Haste's +2.
    pub(in crate::runtime) fn buff_ac(&self, who: Who, ac: i32) -> i32 {
        let dex = self.who_mod(who, Ability::Dex);
        let unarmored = self.worn(who, crate::defs::EquipSlot::Body).is_none();
        let mut out = ac;
        for b in conditions::buffs(self.who_conditions(who)) {
            match b {
                conditions::Buff::AcBase { base } if unarmored => out = out.max(base + dex),
                // (Barkskin: at least 16, whatever it wears.)
                conditions::Buff::AcMin { ac } => out = out.max(*ac),
                _ => {}
            }
        }
        for b in conditions::buffs(self.who_conditions(who)) {
            match b {
                conditions::Buff::Ac { bonus } => out += bonus,
                conditions::Buff::Haste => out += 2,
                conditions::Buff::Bond { .. } => out += 1,
                _ => {}
            }
        }
        out - self.corroded_armor(who)
    }

    /// Speed with the buffs (Longstrider, Ray of Frost's slowing; Haste doubles it).
    pub(in crate::runtime) fn buff_speed(&self, who: Who, speed: u32) -> u32 {
        let mut s = speed as i32;
        let (mut haste, mut times) = (false, 1.0f32);
        for b in conditions::buffs(self.who_conditions(who)) {
            match b {
                conditions::Buff::Speed { feet } => s += feet,
                conditions::Buff::Haste => haste = true,
                conditions::Buff::SpeedTimes { times: t } => times = times.min(*t),
                // (Levitate: hanging in the air, it can't walk.)
                conditions::Buff::Levitated { .. } => return 0,
                _ => {}
            }
        }
        ((s.max(0) * if haste { 2 } else { 1 }) as f32 * times.max(0.0)) as u32
    }

    /// `who` falls from where a spell held it in the air (Reverse Gravity's end): `dice` bludgeoning damage, none
    /// with Feather Fall, and it lands Prone (SRD 5.2.1, *Falling*).
    pub(in crate::runtime) fn fall_down(&mut self, who: Who, dice: &str) {
        let feather = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::FeatherFall));
        let n = if feather { 0 } else { crate::srd::Expr::parse(dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32 };
        let name = self.who_name(who);
        let line = format!("{name}: {} ", crate::lang::tr_ui("falls,"));
        if self.fight.is_some() {
            self.damage_said_of(line, who, &[(n, Some(crate::srd::DamageType::Bludgeoning))], None, crate::srd::HitKind::Plain);
            if n > 0 {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::apply_from(l, &ConditionSpec::new(Condition::Prone, 0.0), "fall");
                }
            }
        } else {
            self.ui.toast(format!("{line}{n}"));
            if n > 0 {
                self.hurt_who(who, n, Some(crate::srd::DamageType::Bludgeoning));
            }
        }
    }

    /// Whether `who` hangs in the air (`Buff::Levitated`: Levitate, Reverse Gravity).
    pub(in crate::runtime) fn aloft(&self, who: Who) -> bool {
        conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Levitated { .. }))
    }

    /// Whether a melee attack between `a` and `b` can't reach for the height between them: one hangs in the air
    /// (`Buff::Levitated`) and the other neither hangs nor flies.
    pub(in crate::runtime) fn out_of_melee_height(&self, a: Who, b: Who) -> bool {
        let (ua, ub) = (self.aloft(a), self.aloft(b));
        (ua && !ub && !self.who_flies(b)) || (ub && !ua && !self.who_flies(a)) || self.chasm_apart(a, b)
    }

    /// Damage types the buffs resist (Stoneskin, Protection from Poison).
    pub(in crate::runtime) fn buff_resistances(&self, who: Who) -> Vec<String> {
        conditions::buffs(self.who_conditions(who))
            .filter_map(|b| match b {
                conditions::Buff::Resistance { types } => Some(types.clone()),
                conditions::Buff::Bond { .. } => Some(vec!["all".to_string()]),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// Mode for a saving throw from a spell buff on the saver (Bless / Bane add or take a die;
    /// Haste: advantage on DEX).
    pub(super) fn buff_save_mode(&self, who: Who, what: &str) -> Mode {
        let haste = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Haste));
        // (A save against poison: Antitoxin, Protection from Poison, a dwarf's resilience.)
        let poison = if self.resolving.poison_save { self.poison_save_mode(who) } else { Mode::Normal };
        if haste && (what.eq_ignore_ascii_case("dex") || what.eq_ignore_ascii_case("save:dex")) {
            Mode::Advantage
        } else {
            poison
        }
    }

    /// Time Stop (`SpellPart::ExtraTurns`): `caster` takes `dice` turns in a row after this one (in a fight).
    fn extra_turns(&mut self, caster: Who, dice: &str) {
        let n = crate::srd::Expr::parse(dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as u32;
        let Some(c) = &mut self.fight else { return };
        if n == 0 || c.current().who != caster {
            return;
        }
        c.stopped = Some((caster, n));
        let name = self.who_name(caster);
        self.fight_log(format!("{name}: {} {n}", crate::lang::tr_ui("time stops, turns in a row:")));
    }

    /// `by` affects `other` (an attack, a spell reaching it, damage): stopped time of `by`'s ends (Time Stop: the
    /// turns in a row it had left are lost; the one it is in goes on).
    pub(in crate::runtime) fn time_stop_broken(&mut self, by: Who, other: Who) {
        let Some(c) = &mut self.fight else { return };
        if by == other || c.stopped.is_none_or(|(w, _)| w != by) {
            return;
        }
        c.stopped = None;
        let name = self.who_name(by);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("time flows again")));
    }

    /// Whether a teleport may end on tile `t`: walkable, on the map, no one and nothing solid there.
    pub(in crate::runtime) fn hop_free(&self, t: TilePos) -> bool {
        let ts = self.ts();
        let (w, h) = (self.loaded.map.width as i32, self.loaded.map.height as i32);
        t.0 >= 0 && t.1 >= 0 && t.0 < w && t.1 < h && !self.tile_blocks_npc(t.0, t.1) && self.who_at(t).is_none() && feet_tile(self.player().pos, ts) != t && !self.loaded.entities.iter().any(|e| e.active && e.solid && feet_tile(e.body.pos, ts) == t)
    }

    /// The tiles a teleport of `who` with spell `d` may end on in a fight now (the picker's overlay): free ones
    /// within its reach, those the caster sees where the spell asks for it; empty for one that goes anywhere on the map.
    pub(super) fn hop_tiles(&self, who: Who, d: &SpellDef) -> Vec<TilePos> {
        let reach = self.spell_reach(who, d).max(1);
        if !d.hops() || reach >= HOP_ANYWHERE {
            return Vec::new();
        }
        let here = self.who_tile(who);
        let mut out = Vec::new();
        for y in here.1 - reach..=here.1 + reach {
            for x in here.0 - reach..=here.0 + reach {
                if self.dist_to(who, (x, y)) <= reach && self.hop_free((x, y)) && (!d.hops_in_sight() || self.sees_place(who, (x, y))) {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// The free tiles straight ahead of `caster` within the range of teleport `d`, the farthest first (cast outside fights).
    fn hops_ahead(&self, caster: Who, d: &SpellDef) -> Vec<TilePos> {
        let from = self.who_tile(caster);
        let (dx, dy) = self.body(caster).unwrap_or(self.player()).facing.dir();
        (1..=d.range.tiles().max(1)).rev().map(|k| (from.0 + dx.round() as i32 * k, from.1 + dy.round() as i32 * k)).filter(|t| self.hop_free(*t)).collect()
    }

    /// Whether teleport `d`, cast by `who` outside a fight, has places to go but none its caster sees (Misty Step when blinded).
    pub(in crate::runtime) fn hops_unseen(&self, who: Who, d: &SpellDef) -> bool {
        let ahead = if d.hops_in_sight() { self.hops_ahead(who, d) } else { Vec::new() };
        !ahead.is_empty() && !ahead.iter().any(|t| self.sees_place(who, *t))
    }

    /// Teleport (Misty Step): `caster` to `point` when it is free and walkable; without a point
    /// (outside fights) to the farthest free tile within the range straight ahead that it may go to.
    fn teleport(&mut self, caster: Who, d: &SpellDef, point: Option<TilePos>) {
        let ts = self.ts();
        let to = match point {
            Some(p) => Some(p).filter(|p| self.hop_free(*p)),
            None => self.hops_ahead(caster, d).into_iter().find(|t| !d.hops_in_sight() || self.sees_place(caster, *t)),
        };
        let name = self.who_name(caster);
        let Some(t) = to else {
            let line = format!("{name}: {}", crate::lang::tr_ui("nowhere to go"));
            if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
            return;
        };
        // (Forcecage: out of the cage only with a Charisma save.)
        if !self.cage_lets_go(caster, t) {
            return;
        }
        let (old, new) = (self.who_pos(caster), feet_spot(t, ts));
        let was = self.who_space(caster);
        match self.who_index(caster) {
            None => {
                self.player_mut().pos = new;
                self.player_mut().move_target = None;
                self.player_mut().moving = false;
            }
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                e.body.pos = new;
                e.body.move_target = None;
                self.occupy(i);
            }
        }
        self.effects.puffs.push((old - vec2(0.0, ts * 0.4), 0.0));
        self.effects.puffs.push((new - vec2(0.0, ts * 0.4), 0.0));
        if self.fight.is_some() {
            self.fight_log(format!("{name} {} {},{}", crate::lang::tr_ui("teleports to"), t.0, t.1));
        }
        self.teleported_out(caster);
        let now = self.who_space(caster);
        self.areas_on_way(caster, &[was, now], false);
    }

    /// An HP pool (Sleep, Color Spray): the targets with the fewest hit points first get
    /// `condition` while `pool` covers them (undead and those immune to charm don't sleep).
    fn hp_pool(&mut self, caster: Who, targets: &[Who], pool: i32, condition: Condition, secs: f32, source: &str) {
        let sleep = condition == Condition::Unconscious;
        let list: Vec<(i32, Who)> = targets
            .iter()
            .copied()
            .filter(|t| !self.fight.as_ref().and_then(|c| c.fighter(*t)).is_some_and(|f| f.out || f.down))
            .filter(|t| !conditions::has(self.who_conditions(*t), condition))
            .filter(|t| !self.who_block(*t).is_some_and(|b| b.immune_to(condition) || (sleep && (b.immune_to(Condition::Charmed) || b.creature_type.eq_ignore_ascii_case("undead")))))
            // (Fey Ancestry: no magical sleep.)
            .filter(|t| !(sleep && self.who_traits(*t).is_some_and(|tr| tr.riders.contains(&crate::classes::FeatureEffect::NoMagicSleep))))
            .map(|t| (self.who_hp(t).0, t))
            .filter(|(hp, _)| *hp > 0)
            .collect();
        let tag = self.who_tag(caster);
        // (Asleep from a spell: a hit wakes it.)
        let source = if sleep { format!("{}{source}", crate::runtime::poisons::WAKE_ON_HIT) } else { source.to_string() };
        for t in crate::skills::hp_pool_pick(list, pool) {
            if let Some(l) = self.who_conditions_mut(t) {
                conditions::apply_from(l, &ConditionSpec::new(condition, secs), &source);
                conditions::set_origin(l, condition, &tag, 0);
            }
            let tname = self.who_name(t);
            self.fight_log(format!("{tname}: {}", crate::lang::tr_ui(condition.name())));
        }
    }

    /// True Strike: advantage on `who`'s next attack (against the marked creature), spent now.
    pub(super) fn take_next_attack(&mut self, who: Who, target: Who) -> bool {
        let tag = self.who_tag(target);
        let Some(l) = self.who_conditions_mut(who) else { return false };
        let k = l.iter().position(|a| matches!(&a.buff, Some(conditions::Buff::NextAttack { mark }) if mark.is_empty() || *mark == tag));
        k.map(|k| l.remove(k)).is_some()
    }

    /// Whether attacks at `target` have advantage from its buffs (Shining Smite; Guiding Bolt's
    /// once, spent now).
    pub(super) fn take_exposed(&mut self, target: Who) -> bool {
        let Some(l) = self.who_conditions_mut(target) else { return false };
        let k = l.iter().position(|a| matches!(a.buff, Some(conditions::Buff::Exposed { .. })));
        let Some(k) = k else { return false };
        if matches!(l[k].buff, Some(conditions::Buff::Exposed { once: true })) {
            l.remove(k);
        }
        true
    }

    /// What `who`'s buffs add to its weapon's damage (negative: Ray of Enfeeblement), rolled.
    pub(super) fn damage_die(&self, who: Who) -> i32 {
        let roll = |d: &str| crate::srd::Expr::parse(d).map(|e| e.roll(&crate::srd::dice::NoMods).total).unwrap_or(0) as i32;
        conditions::buffs(self.who_conditions(who)).map(|b| if let conditions::Buff::DamageDie { dice, minus } = b { roll(dice) * if *minus { -1 } else { 1 } } else { 0 }).sum()
    }

    /// The buffs' damage on `who`'s weapon hit on `target` (Divine Favor, Hunter's Mark against
    /// the marked one, a smite's once): dice and type; one-hit ones are spent.
    pub(super) fn hit_buffs(&mut self, who: Who, target: Who) -> Vec<(String, Option<crate::srd::DamageType>)> {
        let tag = self.who_tag(target);
        let Some(l) = self.who_conditions_mut(who) else { return Vec::new() };
        let mut out = Vec::new();
        l.retain(|a| {
            let Some(conditions::Buff::HitDamage { dice, damage_type, mark, once }) = &a.buff else { return true };
            if !mark.is_empty() && *mark != tag {
                return true;
            }
            out.push((dice.clone(), *damage_type));
            !*once
        });
        out
    }

    /// `who`'s creature type (a stat block's: `beast`, `fiend (demon)`); the hero and characters without one are
    /// `humanoid`.
    pub(in crate::runtime) fn who_kind(&self, who: Who) -> String {
        self.who_block(who).map(|b| b.creature_type).filter(|k| !k.trim().is_empty()).unwrap_or_else(|| "humanoid".into())
    }

    /// Forced movement (`SpellPart::Push`, `Buff::Compelled`): `who` moves up to `tiles` straight away from tile
    /// `from` (toward it with `toward`), tile by tile while its whole space is free there (no wall, drop or other
    /// creature; a diagonal not between two walls): no opportunity attacks. A chasm on the way (not for a flier)
    /// stops it on the last ground square, and `edge` says what then: it stays, or the save to catch the edge
    /// (`chasms.rs`). A bystander (no combatant) is not moved. The tiles it moved.
    pub(in crate::runtime) fn force_move(&mut self, who: Who, from: TilePos, tiles: i32, toward: bool, edge: crate::runtime::chasms::Edge) -> i32 {
        let start = self.who_tile(who);
        let (mut dx, mut dy) = ((start.0 - from.0) as f32, (start.1 - from.1) as f32);
        if (dx == 0.0 && dy == 0.0) || self.bystander(who) {
            return 0;
        }
        if toward {
            (dx, dy) = (-dx, -dy);
        }
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        let n = self.space_n(who);
        let others: Vec<TilePos> = self.fighter_tiles(who).into_iter().map(|(_, _, p)| p).collect();
        let fly = self.who_flies(who);
        let mut last = start;
        let mut moved = 0;
        let mut way = vec![self.who_space(who)];
        let mut chasm = None;
        for k in 1..=tiles.max(0) {
            let t = (start.0 + (ux * k as f32).round() as i32, start.1 + (uy * k as f32).round() as i32);
            if t == last {
                continue;
            }
            // (Over the edge of a chasm: what happens there is the edge's; `chasms.rs`.)
            if !fly {
                if let Some(c) = self.chasm_in_space(t, n) {
                    chasm = Some(c);
                    break;
                }
            }
            let Some((space, false)) = self.space_for(t, n, fly) else { break };
            if space.iter().any(|p| others.contains(p)) {
                break;
            }
            // (Toward the caster: never onto it; out of a fight the hero's tile is taken too.)
            if self.fight.is_none() && who != Who::HERO && space.contains(&self.who_tile(Who::HERO)) {
                break;
            }
            let (sx, sy) = (t.0 - last.0, t.1 - last.1);
            if sx != 0 && sy != 0 && !super::diagonal_ok(self.closed_for((last.0 + sx, last.1), fly), self.closed_for((last.0, last.1 + sy), fly)) {
                break;
            }
            last = t;
            moved += 1;
            way.push(space);
        }
        if last != start {
            self.put_space(who, last, n);
            // (Into a lasting area, through one: confused or compelled it walks there itself.)
            self.areas_on_way(who, &way, matches!(edge, crate::runtime::chasms::Edge::Stops));
        }
        let gone = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.out);
        if let Some(at) = chasm.filter(|_| !gone) {
            self.pushed_to_chasm(who, last, at, edge);
        }
        moved
    }

    /// Puts `who`, `n` tiles wide, on tile `t`, wherever it was going (pushed, thrown).
    pub(in crate::runtime) fn put_space(&mut self, who: Who, t: TilePos, n: i32) {
        let p = if n > 1 { self.space_feet(crate::srd::combat::space_anchor(t, n), n) } else { feet_spot(t, self.ts()) };
        match self.who_index(who) {
            None => {
                self.player_mut().pos = p;
                self.player_mut().move_target = None;
                self.player_mut().moving = false;
            }
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                e.body.pos = p;
                e.body.move_target = None;
                self.occupy(i);
            }
        }
    }

    /// `who`'s turn starts confused (`Buff::Confused`: Confusion; `Buff::Maddened`, with a d8 of its own: a gibbering mouther's babble): no bonus action, and the d10 says what it does (SRD 5.2.1): 1 it
    /// uses all its movement in a random direction and takes no action, 2 to 6 it neither moves nor acts, 7 or 8 it stays and
    /// makes one melee attack against a random creature within reach (nobody there: no action), 9 or 10 it chooses.
    pub(super) fn confused_turn(&mut self, who: Who) {
        // (A gibbering mouther's babble: this turn alone, a d8.)
        let mad = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Maddened));
        if !mad && !conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Confused)) {
            return;
        }
        let die = crate::srd::dice::die(if mad { 8 } else { 10 });
        let name = self.who_name(who);
        // (What the d8 says, as Confusion's d10 says it.)
        let roll = match die {
            n if !mad => n,
            1..=4 => 2,
            5 | 6 => 1,
            _ => 7,
        };
        if let Some(l) = self.who_conditions_mut(who).filter(|_| mad) {
            l.retain(|a| !matches!(a.buff, Some(conditions::Buff::Maddened)));
        }
        let does = match roll {
            1 => "confused, wanders off",
            2..=6 => "confused, does nothing",
            7 | 8 => "confused, strikes at random",
            _ => "confused, but knows what it does",
        };
        self.fight_log(format!("{name}: {} ({die})", crate::lang::tr_ui(does)));
        let Some(c) = self.fight.as_mut() else { return };
        c.turn.bonus = true;
        if roll >= 9 {
            return;
        }
        let speed = c.turn.speed;
        (c.turn.moved, c.turn.ai_walked, c.turn.action, c.turn.attacks_left) = (speed, true, true, 0);
        c.turn.multi.clear();
        if roll == 1 {
            // (1 north, 2 east, 3 south, 4 west. It walks: never over an edge.)
            let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][crate::srd::dice::die(4) as usize - 1];
            let here = self.who_tile(who);
            let n = self.force_move(who, (here.0 - dx, here.1 - dy), (speed / 5) as i32, false, crate::runtime::chasms::Edge::Stops);
            if n > 0 {
                self.fight_log(format!("{name}: {} {}", crate::lang::tr_ui("moves"), crate::lang::feet((n * 5) as f32)));
            }
        } else if roll >= 7 {
            let specs: Vec<AttackSpec> = self.attack_specs(who).into_iter().filter(|s| !s.ranged).collect();
            let Some(c) = &self.fight else { return };
            let near: Vec<(Who, AttackSpec)> = c.order.iter().filter(|f| f.who != who && !f.out).filter_map(|f| specs.iter().find(|s| self.can_attack(who, f.who, s).is_ok()).map(|s| (f.who, s.clone()))).collect();
            if !near.is_empty() {
                let (t, spec) = &near[crate::srd::dice::die(near.len() as u32) as usize - 1];
                self.make_attack(who, *t, spec);
            }
        }
    }

    /// `who`'s turn starts under a compulsion (`Buff::Compelled`: Compulsion, Eyebite's panic, Irresistible
    /// Dance): it uses all its movement walking away from (toward) the one who compelled it, or dances where it
    /// stands.
    pub(super) fn compelled_turn(&mut self, who: Who) {
        let Some((toward, in_place, mark)) = conditions::buffs(self.who_conditions(who)).find_map(|b| if let conditions::Buff::Compelled { toward, in_place, mark } = b { Some((*toward, *in_place, mark.clone())) } else { None }) else { return };
        let Some(speed) = self.fight.as_ref().map(|c| c.turn.speed) else { return };
        let name = self.who_name(who);
        if in_place {
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("dances")));
        } else if let Some(by) = self.who_of_tag(&mark).filter(|b| *b != who) {
            let from = self.who_tile(by);
            // (Compelled, it walks itself: never over a chasm's edge, SRD 5.2.1 Compulsion's "obviously deadly hazards".)
            let n = self.force_move(who, from, (speed / 5) as i32, toward, crate::runtime::chasms::Edge::Stops);
            self.fight_log(format!("{name}: {} {}", crate::lang::tr_ui(if toward { "walks toward the caster" } else { "walks away from the caster" }), crate::lang::feet((n * 5) as f32)));
        }
        if let Some(c) = self.fight.as_mut() {
            c.turn.moved = c.turn.speed;
        }
    }

    /// Fire Shield (`Buff::Retaliate`): `attacker` hit `target` with a melee attack from next to it: the
    /// target's shield hurts it.
    pub(super) fn retaliate(&mut self, attacker: Who, target: Who) {
        if attacker == target || self.who_dist(attacker, target) > 1 {
            return;
        }
        let list: Vec<(String, Option<crate::srd::DamageType>, String)> = self.who_conditions(target).iter().filter_map(|a| if let Some(conditions::Buff::Retaliate { dice, damage_type }) = &a.buff { Some((dice.clone(), *damage_type, a.source.clone())) } else { None }).collect();
        for (dice, kind, source) in list {
            if self.fight.as_ref().and_then(|c| c.fighter(attacker)).is_none_or(|f| f.out || f.down) {
                return;
            }
            let n = crate::srd::Expr::parse(&dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
            let spell = source.split('@').next().and_then(|id| self.project.db.spell(id)).map_or_else(|| crate::lang::tr_ui("Retaliation").into_owned(), |d| crate::lang::tr(&d.name));
            let aname = self.who_name(attacker);
            self.damage_said(format!("{aname}: {spell} "), attacker, n, kind, Some(target));
        }
    }

    /// The spellcasting ability of `who` (a monster's, a class's; INT without).
    pub(super) fn spell_ability(&self, who: Who) -> Ability {
        if let Some(sc) = self.monster_casting(who) {
            return sc.ability;
        }
        if let Some(a) = self.resolving.ability.get() {
            return a;
        }
        self.spellcasting(who).map_or(Ability::Int, |(_, sc, _)| sc.ability)
    }

    /// Dispel Magic on `t`: the spells on it (its conditions' and boons' sources, a shape, a
    /// summons) end.
    pub(super) fn dispel_on(&mut self, caster: Who, t: Who, slot: u32) {
        let mut sources: Vec<String> = self.who_conditions(t).iter().map(|a| a.source.trim_start_matches(crate::runtime::poisons::WAKE_ON_HIT).to_string()).filter(|s| s.contains('@')).collect();
        match t {
            // (The hero's shape is on his record, another's on its entity; he is no summons.)
            Who::HERO => sources.extend(self.world.hero.shape.as_ref().map(|s| s.source.clone())),
            w => {
                if let Some(i) = self.who_index(w) {
                    let e = &self.loaded.entities[i];
                    sources.extend(e.shape.as_ref().map(|s| s.orig_source()));
                    sources.extend(e.summon.as_ref().map(|s| s.source.clone()));
                }
            }
        }
        sources.retain(|s| s.contains('@'));
        sources.sort();
        sources.dedup();
        if sources.is_empty() {
            let name = self.who_name(t);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("no magic to end")));
        }
        for src in sources {
            self.dispel_source(caster, &src, slot);
        }
    }

    /// Dispel Magic at tile `p`: the lasting areas there end.
    pub(super) fn dispel_areas_at(&mut self, caster: Who, p: TilePos, slot: u32) {
        for src in self.area_sources_at(p) {
            self.dispel_source(caster, &src, slot);
        }
    }

    /// One spell (`source` = `id@who`) ends: at once up to `slot`'s level, else a check of the
    /// caster's spellcasting ability against DC 10 + its level. True when it ended.
    pub(super) fn dispel_source(&mut self, caster: Who, source: &str, slot: u32) -> bool {
        let id = source.split('@').next().unwrap_or("");
        let Some(d) = self.project.db.spell(id).cloned() else { return false };
        let name = crate::lang::tr(&d.name).to_string();
        if d.level > slot {
            let a = self.spell_ability(caster);
            let ok = self.who_check(caster, a.id(), 10 + d.level as i32, false).is_some_and(|r| r.success == Some(true));
            if !ok {
                self.fight_log(format!("{name}: {}", crate::lang::tr_ui("holds")));
                return false;
            }
        }
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("ends")));
        // (The caster still concentrating on it: everything it gave ends.)
        let by = source.split_once('@').and_then(|(_, b)| self.who_of_tag(b));
        if let Some(b) = by {
            if self.concentration_of(b).as_deref() == Some(source) {
                self.end_concentration(b);
                return true;
            }
        }
        crate::srd::conditions::remove_source(&mut self.world.hero.effects, source);
        let wake = format!("{}{source}", crate::runtime::poisons::WAKE_ON_HIT);
        crate::srd::conditions::remove_source(&mut self.world.hero.effects, &wake);
        for effects in self.all_effects_mut() {
            crate::srd::conditions::remove_source(effects, source);
            crate::srd::conditions::remove_source(effects, &wake);
        }
        self.end_shapes_of(source);
        self.end_areas_of(source);
        true
    }

    /// `who` made an attack roll, cast a spell or dealt damage: its Sanctuary is over, and what ends then (Invisibility,
    /// `SpellPart::Ends`' `acts`), with the concentration that kept it on it alone.
    pub(in crate::runtime) fn acted_openly(&mut self, who: Who) {
        let over = |a: &conditions::ActiveCondition| a.act_ends || matches!(a.buff, Some(conditions::Buff::Sanctuary { .. }));
        let sources: Vec<String> = self.who_conditions(who).iter().filter(|a| over(a)).map(|a| a.source.clone()).collect();
        if sources.is_empty() {
            return;
        }
        if let Some(l) = self.who_conditions_mut(who) {
            l.retain(|a| !over(a));
        }
        let name = self.who_name(who);
        for source in sources {
            let spell = self.source_name(&source);
            if self.fight.is_some() && !spell.is_empty() {
                self.fight_log(format!("{name}: {spell} {}", crate::lang::tr_ui("ends")));
            }
            self.unborne(&source);
        }
    }

    /// Nobody bears what the spell of `source` gave any more: whoever concentrates on it needn't.
    pub(in crate::runtime) fn unborne(&mut self, source: &str) {
        let Some(by) = conditions::caster_tag(source).and_then(|t| self.who_of_tag(t)) else { return };
        let bears = |l: &[conditions::ActiveCondition]| l.iter().any(|a| a.source == source && !matches!(a.buff, Some(conditions::Buff::Again { .. })));
        let others = bears(&self.world.hero.effects) || self.loaded.entities.iter().any(|e| bears(self.effects_of(e)));
        if !others && self.concentration_of(by).as_deref() == Some(source) {
            self.end_concentration(by);
        }
    }

    /// Whether `target`'s Sanctuary keeps `who` from it: a WIS save, or what it was about to do to it is lost.
    fn sanctuary_holds(&mut self, who: Who, target: Who) -> bool {
        let sanctuary = conditions::buffs(self.who_conditions(target)).find_map(|b| if let conditions::Buff::Sanctuary { dc } = b { Some(*dc) } else { None });
        let Some(dc) = sanctuary else { return false };
        if self.who_check(who, "wis", dc.max(1), true).is_some_and(|r| r.success == Some(true)) {
            return false;
        }
        let line = format!("{}: {} ({}: {})", self.who_name(who), crate::lang::tr_ui("can't bring itself to attack"), self.who_name(target), crate::lang::tr_ui("Sanctuary"));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        true
    }

    /// SRD 5.2.1, *Sanctuary*: "any creature who targets the warded creature with an attack roll or a damaging spell"; "doesn't
    /// protect the warded creature from areas of effect". Whether it keeps `caster`'s spell `d` from `target`.
    fn sanctuary_from_spell(&mut self, caster: Who, target: Who, d: &SpellDef) -> bool {
        let damaging = d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. } | SpellPart::Damage { .. } | SpellPart::Later { .. } | SpellPart::Repeat { damage: true, .. }));
        damaging && d.area.is_none() && caster != target && self.resolving.action.is_none() && self.sanctuary_holds(caster, target)
    }

    /// Defences against `who`'s attack on `target` before the roll: Sanctuary (a WIS save or the
    /// attack is lost), Mirror Image (an image takes it). True when the
    /// attack is over.
    pub(super) fn defences_before(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        // (A spell's was asked before it, `sanctuary_from_spell`; the one its orb leaps to is a target of its own.)
        if (!spec.spell || spec.from.is_some()) && self.sanctuary_holds(who, target) {
            return true;
        }
        let (aname, tname) = (self.who_name(who), self.who_name(target));
        let images = conditions::buffs(self.who_conditions(target)).find_map(|b| if let conditions::Buff::Images { count } = b { Some(*count) } else { None }).unwrap_or(0);
        if images > 0 && !self.sees_truly(who, target) {
            let need = match images {
                1 => 11,
                2 => 8,
                _ => 6,
            };
            if crate::srd::dice::die(20) >= need {
                let ac = 10 + self.who_mod(target, Ability::Dex);
                let hit = crate::srd::dice::die(20) as i32 + spec.bonus >= ac;
                if hit {
                    if let Some(l) = self.who_conditions_mut(target) {
                        for a in l.iter_mut() {
                            if let Some(conditions::Buff::Images { count }) = &mut a.buff {
                                *count = count.saturating_sub(1);
                            }
                        }
                        l.retain(|a| !matches!(a.buff, Some(conditions::Buff::Images { count: 0 })));
                    }
                    self.fight_log(format!("{aname} > {tname}: {}", crate::lang::tr_ui("an image vanishes")));
                } else {
                    self.fight_log(format!("{aname} > {tname}: {}", crate::lang::tr_ui("misses an image")));
                }
                return true;
            }
        }
        false
    }

    /// Whether `who` sees `target` as it is (blindsight or truesight in range: no Blur, no image).
    fn sees_truly(&self, who: Who, target: Who) -> bool {
        let feet = self.who_dist(who, target) as u32 * 5;
        [crate::srd::conditions::Sense::Blindsight, crate::srd::conditions::Sense::Truesight].into_iter().any(|s| {
            let r = self.sense_of(who, s);
            r > 0 && feet <= r
        })
    }

    /// Disadvantage on `who`'s attack from `target`'s defences: Blur, Protection from Evil and Good.
    pub(super) fn defence_disadvantage(&self, who: Who, target: Who) -> bool {
        let kind = self.who_block(who).map(|b| b.creature_type.to_ascii_lowercase()).unwrap_or_default();
        conditions::buffs(self.who_conditions(target)).any(|b| match b {
            conditions::Buff::Blur => !self.sees_truly(who, target),
            conditions::Buff::Warded { types } => !kind.is_empty() && types.iter().any(|t| kind.contains(&t.to_ascii_lowercase())),
            // (Holy Aura, Foresight: every attacker.)
            conditions::Buff::Guarded => true,
            _ => false,
        })
    }

    /// Death Ward on `who`: spent, true (it stays at 1 HP).
    pub(in crate::runtime) fn death_ward(&mut self, who: Who) -> bool {
        let Some(l) = self.who_conditions_mut(who) else { return false };
        let k = l.iter().position(|a| matches!(a.buff, Some(conditions::Buff::DeathWard)));
        let warded = k.map(|k| l.remove(k)).is_some();
        if warded {
            let name = self.who_name(who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("Death Ward")));
        }
        warded
    }

    /// The Warding Bonds in force: who is protected, who cast it (`None`: not on this map) and its effect's source.
    fn bonds(&self) -> Vec<(Who, Option<Who>, String)> {
        let members = self.world.party.members.iter().map(|c| Who::of(crate::runtime::companions::member_uid(c)));
        let others = self.loaded.entities.iter().filter(|e| !e.person.own_effects.is_empty()).map(|e| e.who());
        let mut out: Vec<(Who, Option<Who>, String)> = Vec::new();
        for w in std::iter::once(Who::HERO).chain(members).chain(others) {
            for a in self.who_conditions(w) {
                if let Some(conditions::Buff::Bond { mark }) = &a.buff {
                    if !out.iter().any(|b| b.0 == w && b.2 == a.source) {
                        out.push((w, self.who_of_tag(mark), a.source.clone()));
                    }
                }
            }
        }
        out
    }

    /// SRD 5.2.1, *Warding Bond*: it ends when its caster drops to 0 hit points or the two are more than 60 feet apart (one of
    /// them on another map too). Asked before damage is shared and once a frame.
    pub(in crate::runtime) fn end_broken_bonds(&mut self) {
        for (who, by, source) in self.bonds() {
            let holds = by.is_some_and(|by| self.who_hp(by).0 > 0 && self.body(who).is_some() && self.who_dist(who, by) <= BOND_TILES);
            if !holds {
                self.end_bond(who, by, &source);
            }
        }
    }

    /// Warding Bond cast (as `source`) on `who`: any other bond `who` is part of, as the protected or as the caster, ends.
    fn end_bonds_cast_again(&mut self, who: Who, source: &str) {
        for (held, by, old) in self.bonds() {
            if (held == who && old != source) || (held != who && by == Some(who)) {
                self.end_bond(held, by, &old);
            }
        }
    }

    /// One Warding Bond on `who` ends, said when either of the two is of the party.
    fn end_bond(&mut self, who: Who, by: Option<Who>, source: &str) {
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::remove_source(l, source);
        }
        let told = if self.sheet(who).is_some() { who } else { by.unwrap_or(who) };
        self.partys_note(told, format!("{}: {}", crate::lang::tr_ui("Warding Bond"), crate::lang::tr_ui("ends")));
    }

    /// Warding Bond: the caster bound to `who` takes the same damage (`n`).
    fn share_bond(&mut self, who: Who, n: i32) {
        let tag = self.who_tag(who);
        let Some(by) = conditions::buffs(self.who_conditions(who)).find_map(|b| if let conditions::Buff::Bond { mark } = b { self.who_of_tag(mark) } else { None }) else { return };
        // (Not back and forth between two bonded ones; a caster down or dead holds no bond.)
        if by == who || self.who_hp(by).0 <= 0 || conditions::buffs(self.who_conditions(by)).any(|b| matches!(b, conditions::Buff::Bond { mark } if *mark == tag)) {
            return;
        }
        let name = self.who_name(by);
        let what = crate::lang::tr_ui("Warding Bond");
        if self.fight.is_some() {
            self.damage_said_of(format!("{name}: {what} "), by, &[(n, None)], None, crate::srd::HitKind::Plain);
            return;
        }
        self.partys_note(by, format!("{name}: {what} ({n})"));
        self.hurt_who(by, n, None);
    }

    /// What `caster`'s features add to spell `d`'s damage (Agonizing Blast, Empowered Evocation).
    pub(in crate::runtime) fn spell_damage_bonus(&self, caster: Who, d: &SpellDef) -> i32 {
        let Some(t) = self.who_traits(caster) else { return 0 };
        t.riders
            .iter()
            .filter_map(|e| match e {
                crate::classes::FeatureEffect::SpellDamageBonus { spell, school, ability } if (!spell.is_empty() && *spell == d.id) || (!school.is_empty() && school.eq_ignore_ascii_case(&d.school)) => Some(self.who_mod(caster, *ability)),
                _ => None,
            })
            .sum()
    }
}

/// Whether a spell may be cast this turn: SRD 5.2.1, *One Spell with a Spell Slot per Turn* (`spent`: a slot was spent
/// on this turn already; `uses_slot`: this cast spends one).
pub(super) fn slot_allowed(spent: bool, uses_slot: bool) -> bool {
    !(spent && uses_slot)
}

/// How far apart a Warding Bond's two may be, in tiles (60 feet).
const BOND_TILES: i32 = 12;

/// The DC of a concentration save after `damage`: SRD 5.2.1, *Concentration*: 10 or half the damage, whichever is
/// higher, up to 30.
pub(super) fn concentration_dc(damage: i32) -> i32 {
    (damage / 2).clamp(10, 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_spell_slot_a_turn() {
        assert!(slot_allowed(false, true));
        assert!(!slot_allowed(true, true));
        // (A cantrip or a scroll after a slot spell.)
        assert!(slot_allowed(true, false));
    }

    #[test]
    fn the_concentration_dc_is_capped_at_30() {
        assert_eq!(concentration_dc(4), 10);
        assert_eq!(concentration_dc(40), 20);
        assert_eq!(concentration_dc(100), 30);
    }
}
