//! Damage as the fight's log says it: what the target took of it (after resistances, a cloaker's half, a script's change), not
//! what was rolled. What temporary hit points took of it is damage taken too (SRD 5.2.1) and said beside it. And what a hit
//! takes off the target's hit point maximum, which goes by the same numbers.

use super::attack::AttackSpec;
use super::*;

/// What a target took of a hit, by damage type: after its resistances, temporary hit points' share included.
pub(in crate::runtime) type Taken = Vec<(i32, Option<DamageType>)>;

/// How the log says the damage being dealt.
pub(in crate::runtime) enum Said {
    /// A line of its own, which ends with the number ("Goblin: CON 9/15 failed, ").
    Line(String),
    /// The attack's line, which gets it ("… hit" + ", 7").
    Onto(String),
}

impl Game {
    /// Writes the damage `taken` as `said`; `temp`: how much of it temporary hit points took.
    pub(super) fn log_taken(&mut self, said: Option<Said>, taken: i32, temp: i32) {
        let n = if temp > 0 { format!("{taken} ({} {temp})", crate::lang::tr_ui("temporary HP")) } else { taken.to_string() };
        match said {
            Some(Said::Line(l)) => self.fight_log(format!("{l}{n}")),
            Some(Said::Onto(line)) => {
                if let Some(l) = self.fight.as_mut().and_then(|c| c.log.iter_mut().rev().find(|l| **l == line)) {
                    l.push_str(&format!(", {n}"));
                }
            }
            None => {}
        }
    }

    /// Magic's damage `n` of type `t` to `target`, said as `line` and what it takes of it.
    pub(super) fn damage_said(&mut self, line: String, target: Who, n: i32, t: Option<DamageType>, by: Option<Who>) -> Taken {
        self.damage_said_of(line, target, &[(n, t)], by, crate::srd::HitKind::Magical)
    }

    /// Damage of several parts to `target`, said as `line` and what it takes of it.
    pub(super) fn damage_said_of(&mut self, line: String, target: Who, parts: &[(i32, Option<DamageType>)], by: Option<Who>, hit: crate::srd::HitKind) -> Taken {
        if parts.iter().all(|p| p.0 <= 0) {
            self.log_taken(Some(Said::Line(line)), 0, 0);
            return Taken::new();
        }
        self.resolving.said = Some(Said::Line(line));
        self.combat_damage_parts(target, parts, false, by, hit)
    }

    /// Whether what rider `r` takes off the maximum waits for its own save or damage (`hit_riders`).
    pub(super) fn max_hp_later(r: &crate::srd::HitRider) -> bool {
        !r.max_hp.is_none() && (r.save.is_some() || !r.dice.is_empty())
    }

    /// A hit of `who`'s took `taken` from `target`: what its effects without a save take off the hit point maximum (a wraith's
    /// Life Drain), also from one the hit dropped.
    pub(super) fn hit_takes_max_hp(&mut self, who: Who, target: Who, spec: &AttackSpec, taken: &Taken, dropped: bool, advantage: bool) {
        for r in spec.riders.iter().filter(|r| !r.max_hp.is_none() && !Self::max_hp_later(r)) {
            let fits = (dropped || !r.when_dropped) && (advantage || !r.with_advantage) && r.moved_ft <= spec.run_ft && r.max_size.is_none_or(|z| self.who_size(target) <= z);
            if fits && who != target {
                self.lose_max_hp(target, &r.max_hp, taken, false, &spec.name);
            }
        }
    }
}
