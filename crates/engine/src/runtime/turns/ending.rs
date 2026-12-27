//! A fight's end ([`Game::end_combat`]) and what it leaves on the fighters.

use super::*;

impl Game {
    /// At a new round: the party got away (every foe at least [`FLED_TILES`] away from all of
    /// it) or none of the foes can get at it any more (across a chasm, nothing to shoot). The
    /// reason to log, None = the fight goes on.
    pub(super) fn got_away(&self) -> Option<&'static str> {
        let c = self.fight.as_ref()?;
        let foes: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy && !f.out && !f.down).map(|f| f.who).collect();
        let party: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Party && !f.out && !f.down).map(|f| f.who).collect();
        if foes.is_empty() || party.is_empty() {
            return None;
        }
        let far = foes.iter().all(|f| party.iter().all(|p| self.who_dist(*f, *p) >= FLED_TILES as i32));
        if far {
            return Some("You got away.");
        }
        if foes.iter().all(|f| !self.can_get_at_party(*f)) {
            return Some("Your foes can't reach you.");
        }
        None
    }

    /// Ends the fight: party members still down get up on 1 HP, exploration resumes.
    pub(in crate::runtime) fn end_combat(&mut self) {
        // The survivors take back what they threw (the hero's lies there).
        self.return_thrown();
        self.end_action_areas();
        let Some(c) = self.wind_down() else { return };
        // Fliers hovering over water, a pit or a low obstacle land on walkable ground (they walk
        // outside fights).
        for f in c.order.iter().filter(|f| !f.out) {
            let Some(i) = self.who_index(f.who) else { continue };
            if self.who_flies(f.who) && self.terrain_closed(self.who_tile(f.who)) {
                let (body, pos) = (self.loaded.entities[i].body.clone(), self.loaded.entities[i].body.pos);
                self.loaded.entities[i].body.pos = self.free_spot(&body, pos, super::Mover::itself(self.loaded.entities[i].who()));
                self.occupy(i);
            }
        }
        // Half the ammunition shot is found again (the SRD: a minute's search after the fight).
        for (item, n) in &c.shot {
            let back = crate::srd::combat::recovered_ammo(*n);
            if back > 0 {
                self.world.give_item(item, back);
                let name = self.project.db.item(item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
                self.ui.toast(crate::lang::tr_ui("Recovered {} {}").replacen("{}", &back.to_string(), 1).replacen("{}", &name, 1));
            }
        }
        // (The party's turns without foes were no fight: no *Combat end*.)
        if c.order.iter().any(|f| f.side == Side::Enemy) {
            self.fire(crate::events::GameEvent::CombatEnd, super::Source::Map);
            for f in c.order.iter().filter(|f| !f.out) {
                if let Some(uid) = f.who.npc() {
                    self.fire(crate::events::GameEvent::CombatEnd, super::Source::Entity(uid));
                }
            }
        }
        self.saving.autosave_pending = true;
    }

    /// Takes the fight away and undoes what it leaves on the fighters (also when the map is left
    /// during one): rages end (a frenzy's exhaustion), party members still down get up on 1 HP,
    /// and everyone stands up and is let go: prone, a grapple and a net's hold end only on the
    /// fighters' turns, and there are no more turns. The fight, for what else its end does.
    pub(in crate::runtime) fn wind_down(&mut self) -> Option<Box<Combat>> {
        let whos: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter(|f| !f.out).map(|f| f.who).collect());
        for w in whos {
            self.end_rage(w);
        }
        let c = self.fight.take()?;
        // The round the fight ended in counts whole on the clock (one begun and not over).
        if c.begun {
            self.round_passed();
        }
        // (SRD 5.2.1, *Stabilizing*: a stable creature regains 1 HP after 1d4 hours. Party members still down when the
        // fight ends lie stable: the hero comes to after its hours, which pass; a companion gets up after its own.)
        let down: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Party && f.down && !f.out).map(|f| f.who).collect();
        for who in down {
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
        // (What holds until someone's next turn, Shield's armour, has no turn left to end on; a spell still concentrated on
        // keeps its time.)
        let held: Vec<String> = self.concentrating().into_iter().filter_map(|w| self.concentration_of(w)).collect();
        for f in &c.order {
            if let Some(list) = self.who_conditions_mut(f.who) {
                list.retain(|a| a.remaining.is_none_or(|t| t > conditions::THROUGH_NEXT_TURN) || held.contains(&a.source));
            }
            // (A knocked-out foe stays unconscious where it lies.)
            if self.who_index(f.who).is_some_and(|i| self.loaded.entities[i].lying.knocked_out) {
                continue;
            }
            if let Some(list) = self.who_conditions_mut(f.who) {
                conditions::remove(list, Condition::Unconscious);
                conditions::remove(list, Condition::Prone);
                // (A spell's restraint, a web, keeps its own time.)
                list.retain(|a| !(a.condition == Some(Condition::Grappled) || (a.condition == Some(Condition::Restrained) && a.remaining.is_none() && a.source.is_empty())));
                // (What a monster's action gave until a save, an escape or its end, without a time: there are no more turns for them, nor
                // for a save still to be repeated, but the one after a long rest. Stone stays stone, a curse a curse.)
                list.retain(|a| (a.remaining.is_some() && a.repeat.is_none()) || a.repeat.as_ref().is_some_and(|r| r.rest) || !a.source.starts_with(conditions::ACTION) || a.condition == Some(Condition::Petrified) || matches!(a.buff, Some(conditions::Buff::Curse { .. })));
            }
        }
        // (The hero lies paralyzed long after the fight, a phase spider's hour: the time passes at once, as when it comes to.)
        let numb = |a: &conditions::ActiveCondition| a.source.starts_with(conditions::ACTION) && a.condition != Some(Condition::Petrified) && !conditions::can_act(std::slice::from_ref(a));
        let hours = self.who_conditions(Who::HERO).iter().filter(|a| numb(a)).filter_map(|a| a.remaining).fold(0.0, f32::max) / 3600.0;
        if hours > 1.0 / 60.0 + 1e-3 && self.world.hero.hp != Some(0) {
            self.advance_time(hours);
            self.ui.toast(crate::lang::tr_ui("You can move again after a while.").into_owned());
        }
        Some(c)
    }

    /// Fighters of the enemy side that are no longer hostile to the player (*Set faction* after
    /// "Spare him", a script) or are gone (defeated by *Defeat all enemies* / `defeat_enemies()`, an
    /// event, removed) leave the fight; the fight ends when no enemy is left.
    pub(in crate::runtime) fn drop_peaceful(&mut self) {
        let Some(c) = &self.fight else { return };
        // (Gone: defeated outside the fight's rules, by `defeat_enemies` or an event, or removed.)
        let gone = |g: &Self, who: Who| g.who_index(who).is_none_or(|i| !g.loaded.entities[i].active);
        let left: Vec<(Who, bool)> = c
            .order
            .iter()
            .filter(|f| f.side == Side::Enemy && !f.out)
            .filter_map(|f| {
                if gone(self, f.who) {
                    Some((f.who, true))
                } else {
                    self.who_index(f.who).filter(|&i| !self.loaded.entities[i].hostile).map(|_| (f.who, false))
                }
            })
            .collect();
        if left.is_empty() {
            return;
        }
        let current = c.current().who;
        for (who, dead) in &left {
            let name = self.who_name(*who);
            if let Some(c) = &mut self.fight {
                if let Some(f) = c.fighter_mut(*who) {
                    (f.out, f.down) = (true, false);
                }
                c.log(format!("{name} {}", crate::lang::tr_ui(if *dead { "dies" } else { "stops fighting" })));
            }
        }
        self.check_over();
        // (Its own turn: over.)
        if left.iter().any(|(w, _)| *w == current) && self.fight.as_ref().is_some_and(|c| !c.over) {
            self.next_turn();
        }
    }

    /// Whether the fight is decided: no enemy can fight on, or the whole party is down.
    pub(in crate::runtime) fn check_over(&mut self) {
        let Some(c) = &self.fight else { return };
        // (The party's turns without foes: over once nobody of it is dying any more.)
        if c.order.iter().all(|f| f.side == Side::Party) {
            let dying = c.order.iter().any(|f| !f.out && f.down && !f.saves.stable);
            if !dying {
                if let Some(c) = &mut self.fight {
                    c.over = true;
                }
            }
            return;
        }
        // (A troll at 0 hit points that will regenerate is still in the fight.)
        let enemies = c.order.iter().any(|f| f.side == Side::Enemy && !f.out && (!f.down || self.regenerating_down(f.who)));
        // (The party lost when nobody stands and those down are stable: their death saves are over.)
        let party = c.order.iter().any(|f| f.side == Side::Party && !f.out && (!f.down || !f.saves.stable));
        if !party {
            if let Some(c) = &mut self.fight {
                c.over = true;
            }
            self.fight = None;
            self.world.hero.hp = Some(0);
            self.player_defeated();
            return;
        }
        if !enemies {
            // (One whose regeneration fire stopped dies where it lies.)
            let stopped: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy && !f.out && f.down && f.mon.regen_down).map(|f| f.who).collect();
            for w in stopped {
                self.dies(w);
            }
            if let Some(c) = &mut self.fight {
                c.over = true;
            }
        }
    }
}
