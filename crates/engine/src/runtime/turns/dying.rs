//! At 0 hit points outside a fight (a trap, a fall, a poison, a script's damage): the fallen lie unconscious and roll
//! death saving throws a round apart, no fight and no turns; the others of the party walk on and help.

use super::*;
use crate::runtime::walking::Walking;

/// Seconds between death saves outside a fight while somebody of the party can still help: a round.
const ROUND: f32 = 6.0;
/// The same while nobody can: only long enough that each save is seen.
const ALONE: f32 = 1.2;

/// One of the party at 0 HP outside a fight.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct Dying {
    pub who: Who,
    pub saves: DeathSaves,
    /// Seconds since its last save.
    waited: f32,
}

impl Game {
    /// Someone of the party drops to 0 HP outside a fight, or is hit while lying at 0 HP there: SRD 5.2.1's *Dropping to 0
    /// Hit Points* holds as in a fight, but no fight begins, nobody hostile is there: who is down rolls a death saving
    /// throw every round ([`Game::update_dying`]), a hit while down is a failed one, and whoever stands walks on (the hero
    /// down: the nearest member is walked) and may help. Foes that notice the party start a fight as ever, the saves
    /// rolled so far carried into it ([`Game::dying_into_fight`]).
    pub(in crate::runtime) fn falls_outside_fight(&mut self, who: Who) {
        if self.lies_dying(who) {
            return self.hit_while_dying(who);
        }
        // (Lying stable after a fight or its saves: dying again, one save failed.)
        let stable = self.who_index(who).is_some_and(|i| self.is_down(i));
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &ConditionSpec::new(Condition::Unconscious, 0.0));
        }
        self.turns.dying.push(Dying { who, saves: DeathSaves::default(), waited: 0.0 });
        self.ui.toast(format!("{} {}", self.who_name(who), crate::lang::tr_ui("falls unconscious")));
        match self.who_index(who) {
            Some(i) => self.companion_falls(i),
            None => {
                self.mouse.order = None;
                self.chasms.leap = None;
                self.player_mut().moving = false;
            }
        }
        if stable {
            self.hit_while_dying(who);
        }
    }

    fn hit_while_dying(&mut self, who: Who) {
        let out = self.turns.dying.iter_mut().find(|d| d.who == who).map(|d| d.saves.hit(false));
        if out == Some(DeathOutcome::Dead) {
            self.turns.dying.retain(|d| d.who != who);
            self.dies(who);
        }
    }

    /// Whether `who` lies at 0 HP outside a fight, its death saves not over.
    pub(in crate::runtime) fn lies_dying(&self, who: Who) -> bool {
        self.turns.dying.iter().any(|d| d.who == who)
    }

    /// Whether anyone of the party does: no saving and no resting meanwhile.
    pub(in crate::runtime) fn anyone_dying(&self) -> bool {
        !self.turns.dying.is_empty()
    }

    /// Who of the party on this map stands and can act.
    fn who_stands(&self) -> Vec<Who> {
        self.party_here().into_iter().filter(|w| self.who_hp(*w).0 > 0 && !self.lies_dying(*w) && self.who_index(*w).is_none_or(|i| self.loaded.entities[i].active && !self.is_down(i)) && conditions::can_act(self.who_conditions(*w))).collect()
    }

    /// Every frame outside fights (`dt` 0 while the world stands still): who was healed gets up; the others roll their
    /// death saves, a round apart. Someone of the party who stands next to one gives first aid each round. When nobody is
    /// dying any more, the stable come to after 1d4 hours, as after a fight.
    pub(in crate::runtime) fn update_dying(&mut self, dt: f32) {
        if self.fight.is_some() || self.turns.dying.is_empty() && !self.turns.handed_on {
            return;
        }
        let whos: Vec<Who> = self.turns.dying.iter().map(|d| d.who).collect();
        for who in whos.iter().copied() {
            if self.loaded.entities.who(who).is_none_or(|e| !e.active) {
                self.turns.dying.retain(|d| d.who != who);
            } else if self.who_hp(who).0 > 0 {
                self.up_again(who);
            }
        }
        self.walk_who_stands();
        if dt <= 0.0 || self.game_over.is_some() {
            return;
        }
        for who in whos {
            let helpers = self.who_stands();
            let pace = if self.turns.fast { 0.0 } else if helpers.is_empty() { ALONE } else { ROUND };
            let Some(d) = self.turns.dying.iter_mut().find(|d| d.who == who && !d.saves.stable) else { continue };
            d.waited += dt;
            if d.waited < pace {
                continue;
            }
            d.waited = 0.0;
            if let Some(by) = helpers.into_iter().find(|w| self.who_dist(*w, who) <= 1) {
                self.first_aid(by, who);
                if self.saves_of(who).is_some_and(|s| s.stable) {
                    continue;
                }
            }
            self.death_save(who);
            if self.game_over.is_some() {
                return;
            }
            if self.who_hp(who).0 > 0 && self.lies_dying(who) {
                self.up_again(who);
            }
        }
        if self.turns.dying.iter().all(|d| d.saves.stable) {
            self.dying_settled();
        }
    }

    /// Up again (healed, a natural 20): standing, and when the hero is, the walk is as it was before the fall.
    fn up_again(&mut self, who: Who) {
        self.turns.dying.retain(|d| d.who != who);
        self.revive(who, 0);
        match self.who_index(who) {
            Some(i) => self.companion_healed(i),
            None => self.ui.toast(crate::lang::tr_ui("{} gets back up.").replacen("{}", &self.who_name(who), 1)),
        }
        self.walk_who_stands();
    }

    /// The hero dying: the nearest member who can is walked alone meanwhile. The hero up: the whole party walks again.
    fn walk_who_stands(&mut self) {
        let down = self.lies_dying(Who::HERO);
        if down && self.walked_who().is_hero() {
            let here = self.player().pos;
            let far = |i: &usize| self.loaded.entities[*i].body.pos.distance(here);
            if let Some(i) = (0..self.loaded.entities.len()).filter(|&i| self.walkable(i)).min_by(|a, b| far(a).total_cmp(&far(b))) {
                self.turns.handed_on = true;
                self.set_walking(Walking::Alone(self.loaded.entities[i].who()));
            }
        } else if !down && std::mem::take(&mut self.turns.handed_on) {
            self.set_walking(Walking::Party);
        }
    }

    /// Nobody rolls death saves any more, or the map is left: those still down are stable. The hero comes to after 1d4
    /// hours, which pass; a member lies until its own are over (SRD 5.2.1, *Stabilizing*).
    pub(in crate::runtime) fn dying_settled(&mut self) {
        for d in std::mem::take(&mut self.turns.dying) {
            self.stable_comes_to(d.who);
            if let Some(l) = self.who_conditions_mut(d.who) {
                conditions::remove(l, Condition::Unconscious);
            }
        }
        self.walk_who_stands();
    }

    /// `who` is stable at 0 HP and nobody fights: 1 HP after 1d4 hours.
    pub(super) fn stable_comes_to(&mut self, who: Who) {
        let hours = crate::srd::dice::die(4);
        match (who, self.who_index(who)) {
            (_, Some(i)) if self.loaded.entities[i].companion.is_some() => self.companion_stable(i, hours as f64),
            _ => {
                if who == Who::HERO {
                    self.advance_time(hours as f32);
                    let said = if hours == 1 { crate::lang::tr_ui("You come to after an hour.").into_owned() } else { crate::lang::tr_ui("You come to after {} hours.").replacen("{}", &hours.to_string(), 1) };
                    self.ui.toast(said);
                }
                self.revive(who, 1);
            }
        }
    }

    /// A fight begins while someone is dying: down in it, the saves rolled so far kept.
    pub(super) fn dying_into_fight(&mut self, order: &mut [Fighter]) {
        for d in std::mem::take(&mut self.turns.dying) {
            if let Some(f) = order.iter_mut().find(|f| f.who == d.who) {
                (f.down, f.saves) = (true, d.saves);
            }
            if let Some(i) = self.who_index(d.who) {
                self.companion_down_no_more(i);
            }
        }
    }

    /// The death saves `who` rolls now, in the fight or outside one.
    pub(super) fn saves_of(&mut self, who: Who) -> Option<&mut DeathSaves> {
        match &mut self.fight {
            Some(c) => c.fighter_mut(who).filter(|f| f.down && !f.out).map(|f| &mut f.saves),
            None => self.turns.dying.iter_mut().find(|d| d.who == who).map(|d| &mut d.saves),
        }
    }

    /// What happens to the fallen: into the fight's log, outside a fight a toast.
    pub(super) fn say_of_fallen(&mut self, line: String) {
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
    }
}
