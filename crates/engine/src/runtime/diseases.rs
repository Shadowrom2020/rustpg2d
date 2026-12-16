//! The SRD 5.2.1's magical contagions in play (`diseases.rs`; the code keeps the older word
//! *disease*): the hero catches one (a monster's bite, *Expose to contagion*, `infect()`) after its
//! saving throw, unless immune; its effects show after its onset (exhaustion, a condition); it
//! blocks or halves natural healing, takes hit point maximum every 24 hours, throws a fit when the
//! hero is hurt, and is fought off by saves after long rests or daily at dawn until it ends, or
//! something ends it (*Cure contagion*, `cure_disease()`, a Cure spell part, magic that ends its
//! condition).

use super::Game;
use crate::diseases::{dawn_of, ActiveDisease, Course, DiseaseDef, RestOutcome};
use crate::srd::conditions::{self, Condition, ConditionSpec};
use crate::srd::{DamageType, Mode};

impl Game {
    fn disease_def(&self, id: &str) -> Option<DiseaseDef> {
        self.project.db.disease(id).cloned()
    }

    /// The hero meets contagion `id`: its saving throw (when `save` and it has a DC), then it
    /// waits for its onset. Nothing when the hero has it already or is immune to it.
    pub(super) fn expose_disease(&mut self, id: &str, save: bool) {
        let Some(def) = self.disease_def(id) else {
            eprintln!("[events] Expose to contagion: no contagion '{id}'");
            return;
        };
        if self.world.diseases.iter().any(|d| d.id == id) || self.immune_to(id) {
            return;
        }
        if save && def.dc > 0 && self.world.check(def.save.id(), def.dc, Mode::Normal, true).is_some_and(|r| r.success == Some(true)) {
            return;
        }
        self.catch_disease(&def);
    }

    /// Whether the hero can't catch contagion `id` now (it ended not long ago: Cackle Fever's year).
    fn immune_to(&self, id: &str) -> bool {
        self.world.immune_until.get(id).is_some_and(|t| self.world.total_hours() < *t)
    }

    /// The hero has caught `def` (a failed save): it waits for its onset.
    pub(super) fn catch_disease(&mut self, def: &DiseaseDef) {
        if self.world.diseases.iter().any(|d| d.id == def.id) || self.immune_to(&def.id) {
            return;
        }
        let rolled = if def.onset.is_empty() { 0 } else { crate::srd::Expr::parse(&def.onset).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0) };
        let onset = self.world.total_hours() + def.onset_hours(rolled);
        self.world.diseases.push(ActiveDisease::new(def, onset));
        // (No onset: the effects show at once.)
        self.update_diseases();
    }

    /// Ends the hero's contagion `id` ("" = every one): its condition and lost hit point maximum
    /// go; its exhaustion stays for rests to take away. One that grants immunity can't be caught
    /// again for its days.
    pub(super) fn cure_disease(&mut self, id: &str) -> bool {
        let (gone, kept): (Vec<ActiveDisease>, Vec<ActiveDisease>) = std::mem::take(&mut self.world.diseases).into_iter().partition(|d| id.is_empty() || d.id == id);
        self.world.diseases = kept;
        let now = self.world.total_hours();
        for a in &gone {
            self.end_symptoms(a);
            let Some(def) = self.disease_def(&a.id) else { continue };
            if def.immunity_days > 0 && a.sick {
                self.world.immune_until.insert(def.id.clone(), now + def.immunity_days as f64 * 24.0);
            }
            if a.sick {
                self.ui.toast(crate::lang::tr_ui("{} has ended.").replacen("{}", &crate::lang::tr(&def.name), 1));
            }
        }
        !gone.is_empty()
    }

    /// One contagion of the hero's ends (a Cure spell part with *Contagion*): the sick one first.
    pub(super) fn cure_one_disease(&mut self) -> bool {
        let id = self.world.diseases.iter().find(|d| d.sick).or(self.world.diseases.first()).map(|d| d.id.clone());
        id.is_some_and(|id| self.cure_disease(&id))
    }

    /// Magic ended condition `c` on the hero: the contagions whose condition it is and that end
    /// with it end too (Sight Rot: Heal, Lesser Restoration).
    pub(super) fn condition_ended_by_magic(&mut self, c: Condition) {
        let ids: Vec<String> = self.world.diseases.iter().filter(|a| a.sick).filter_map(|a| self.project.db.disease(&a.id)).filter(|d| d.ends_with_condition && d.condition == Some(c)).map(|d| d.id.clone()).collect();
        for id in ids {
            self.cure_disease(&id);
        }
    }

    fn end_symptoms(&mut self, a: &ActiveDisease) {
        let Some(def) = self.disease_def(&a.id) else { return };
        if let Some(c) = def.condition.filter(|_| a.sick) {
            conditions::remove(&mut self.world.effects, c);
        }
    }

    /// Every frame (cheap): onsets, the hit point maximum a contagion takes every 24 hours, and the
    /// saves of those fought off at dawn.
    pub(super) fn update_diseases(&mut self) {
        if self.world.diseases.is_empty() {
            return;
        }
        let now = self.world.total_hours();
        for k in 0..self.world.diseases.len() {
            let Some(a) = self.world.diseases.get(k).cloned() else { return };
            let Some(def) = self.disease_def(&a.id) else { continue };
            if !a.sick && now >= a.onset_at {
                let d = &mut self.world.diseases[k];
                d.sick = true;
                d.last_loss = Some(now);
                d.last_dawn = Some(dawn_of(now));
                self.ui.toast(crate::lang::tr_ui("You feel sick: {}.").replacen("{}", &crate::lang::tr(&def.name), 1));
                if def.exhaustion > 0 {
                    self.apply_player_effect(&ConditionSpec { level: def.exhaustion, ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
                }
                if let Some(c) = def.condition {
                    self.apply_player_effect(&ConditionSpec::new(c, 0.0));
                }
                continue;
            }
            // Daily at dawn: the save of its course (Sewer Plague), once for each dawn passed.
            if a.sick && def.at_dawn {
                let dawn = dawn_of(now);
                let last = a.last_dawn.unwrap_or(dawn);
                if dawn > last {
                    self.world.diseases[k].last_dawn = Some(dawn);
                    for _ in 0..(dawn - last).min(30) {
                        if !self.world.diseases.iter().any(|d| d.id == def.id) {
                            break;
                        }
                        self.course_save(&def.id);
                    }
                    // (It may have ended: the list changed.)
                    return;
                }
            }
            // Every 24 hours the hit point maximum drops; at 0 the hero dies.
            if a.sick && !def.max_hp_loss.is_empty() && a.last_loss.is_some_and(|t| now - t >= 24.0) {
                let lost = crate::srd::Expr::parse(&def.max_hp_loss).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0).max(1);
                let before = self.player_max_hp() + self.disease_hp_lost();
                let d = &mut self.world.diseases[k];
                d.hp_lost += lost;
                d.last_loss = d.last_loss.map(|t| t + 24.0);
                let left = before - self.disease_hp_lost();
                self.ui.toast(crate::lang::tr_ui("{} weakens you: -{} hit point maximum.").replacen("{}", &crate::lang::tr(&def.name), 1).replacen("{}", &lost.to_string(), 1));
                if left <= 0 {
                    self.world.player_hp = Some(0);
                    self.player_defeated();
                    return;
                }
                let max = self.player_max_hp();
                if self.hp() > max {
                    self.world.player_hp = Some(max);
                }
            }
        }
    }

    /// One save of contagion `id`'s course and what it does (more or less exhaustion, a success
    /// counted, its end).
    fn course_save(&mut self, id: &str) {
        let Some(k) = self.world.diseases.iter().position(|d| d.id == id) else { return };
        let mut a = self.world.diseases[k].clone();
        let Some(def) = self.disease_def(&a.id) else { return };
        if !a.sick || def.course == Course::None {
            return;
        }
        let saved = self.world.check(def.save.id(), a.dc.max(1), Mode::Normal, true).is_some_and(|r| r.success == Some(true));
        let out = a.rest(&def, saved, conditions::exhaustion(&self.world.effects));
        let name = crate::lang::tr(&def.name);
        let exhaustion = def.course == Course::Exhaustion;
        match out {
            RestOutcome::Cured => {
                if exhaustion {
                    conditions::lower_exhaustion(&mut self.world.effects, 1);
                }
                self.world.diseases[k] = a;
                self.cure_disease(&def.id);
                return;
            }
            RestOutcome::Better => {
                if exhaustion {
                    conditions::lower_exhaustion(&mut self.world.effects, 1);
                }
                self.ui.toast(crate::lang::tr_ui("{} eases.").replacen("{}", &name, 1));
            }
            RestOutcome::Worse => {
                if exhaustion {
                    self.apply_player_effect(&ConditionSpec::new(Condition::Exhaustion, 0.0));
                }
                self.ui.toast(crate::lang::tr_ui("{} gets worse.").replacen("{}", &name, 1));
            }
            RestOutcome::Stays => {}
        }
        if let Some(d) = self.world.diseases.get_mut(k) {
            *d = a;
        }
    }

    /// After a long rest: each sick contagion's save of its course (not those fought at dawn).
    pub(super) fn rest_diseases(&mut self) {
        let ids: Vec<String> = self.world.diseases.iter().filter(|a| a.sick).filter(|a| self.project.db.disease(&a.id).is_some_and(|d| !d.at_dawn && d.course != Course::None)).map(|a| a.id.clone()).collect();
        for id in ids {
            self.course_save(&id);
        }
    }

    fn sick_with(&self) -> Vec<DiseaseDef> {
        self.world.diseases.iter().filter(|d| d.sick).filter_map(|d| self.disease_def(&d.id)).collect()
    }

    /// A contagion keeps its exhaustion: long rests don't lower it.
    pub(super) fn disease_keeps_exhaustion(&self) -> bool {
        self.sick_with().iter().any(|d| d.keeps_exhaustion)
    }

    /// Long rests give no hit points.
    pub(super) fn disease_blocks_rest_healing(&self) -> bool {
        self.sick_with().iter().any(|d| d.no_natural_healing || d.no_rest_healing)
    }

    /// What hit dice heal: all, half (Sewer Plague) or nothing (only magic heals).
    pub(super) fn disease_hit_dice_heal(&self, gain: i32) -> i32 {
        let sick = self.sick_with();
        if sick.iter().any(|d| d.no_natural_healing) {
            0
        } else if sick.iter().any(|d| d.half_hit_dice) {
            gain / 2
        } else {
            gain
        }
    }

    /// The hit point maximum the hero's contagions took.
    pub(super) fn disease_hp_lost(&self) -> i32 {
        self.world.diseases.iter().map(|d| d.hp_lost).sum()
    }

    /// The hero was hurt by damage of `kinds`: a contagion's fit (Cackle Fever's laughter) unless a
    /// save at its DC; damage only of the fit's own type (psychic) starts none, and a fit that
    /// asks for exhaustion needs an Exhaustion level.
    pub(super) fn disease_fit(&mut self, kinds: &[Option<DamageType>]) {
        if self.in_disease_fit {
            return;
        }
        let exhausted = conditions::exhaustion(&self.world.effects) > 0;
        let fits: Vec<(DiseaseDef, i32)> = self.world.diseases.iter().filter(|a| a.sick).filter_map(|a| self.disease_def(&a.id).filter(|d| d.when_hurt.is_some()).map(|d| (d, a.dc))).collect();
        for (def, dc) in fits {
            let Some(w) = def.when_hurt.clone() else { continue };
            if (w.exhausted && !exhausted) || (!kinds.is_empty() && kinds.iter().all(|k| k.is_some() && *k == w.damage_type)) {
                continue;
            }
            if self.world.check(def.save.id(), dc.max(1), Mode::Normal, true).is_some_and(|r| r.success == Some(true)) {
                continue;
            }
            // (Its own damage doesn't start another fit.)
            self.in_disease_fit = true;
            self.ui.toast(crate::lang::tr_ui("{} seizes you!").replacen("{}", &crate::lang::tr(&def.name), 1));
            if !w.damage.is_empty() {
                let n = crate::srd::Expr::parse(&w.damage).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0);
                let from = self.player.pos;
                self.hurt_player_by(n.max(1), from, w.damage_type);
            }
            if let Some(c) = w.condition.filter(|_| self.hp() > 0) {
                self.apply_player_effect(&ConditionSpec::new(c, w.seconds));
            }
            self.in_disease_fit = false;
        }
    }

    /// `diseases=` for status: `id:onset@HOURS` (incubating) or `id:sick:DC/SUCCESSES/-HP`.
    pub(super) fn diseases_status(&self) -> String {
        if self.world.diseases.is_empty() {
            return "-".into();
        }
        let now = self.world.total_hours();
        self.world.diseases.iter().map(|d| if d.sick { format!("{}:sick:{}/{}/-{}", d.id, d.dc, d.successes, d.hp_lost) } else { format!("{}:onset@{:.1}", d.id, (d.onset_at - now).max(0.0)) }).collect::<Vec<_>>().join(",")
    }
}
