//! The SRD 5.2.1's magical contagions in play (`diseases.rs`; the code keeps the older word
//! *disease*): the hero and each party member (0.44) catch one (a monster's bite, *Expose to contagion*, `infect()`)
//! after their own saving throw, unless immune; its effects show after its onset (exhaustion, a condition); it
//! blocks or halves natural healing, takes hit point maximum every 24 hours, throws a fit when the
//! one who has it is hurt, and is fought off by saves after long rests or daily at dawn until it ends, or
//! something ends it (*Cure contagion*, `cure_disease()`, a Cure spell part, magic that ends its
//! condition). The hero's and a member's are their `CharacterState::diseases`; a member's run
//! while it is on the map with the hero (one left elsewhere catches up when it is back).

use std::collections::BTreeMap;

use super::turns::Who;
use super::Game;
use crate::diseases::{dawn_of, ActiveDisease, Course, DiseaseDef, RestOutcome};
use crate::srd::conditions::{self, ActiveCondition, Condition, ConditionSpec};
use crate::srd::DamageType;

impl Game {
    fn disease_def(&self, id: &str) -> Option<DiseaseDef> {
        self.project.db.disease(id).cloned()
    }

    /// The contagions `who` has: the hero's, a party member's (here); none for anyone else.
    pub(super) fn diseases_of(&self, who: Who) -> &[ActiveDisease] {
        match who {
            Who::Player => &self.world.hero.diseases,
            Who::Npc(uid) => self.member_save_index(uid).map_or(&[][..], |k| &self.world.companions[k].sheet.diseases),
        }
    }

    fn diseases_mut(&mut self, who: Who) -> Option<&mut Vec<ActiveDisease>> {
        match who {
            Who::Player => Some(&mut self.world.hero.diseases),
            Who::Npc(uid) => {
                let k = self.member_save_index(uid)?;
                Some(&mut self.world.companions[k].sheet.diseases)
            }
        }
    }

    fn immunities_mut(&mut self, who: Who) -> Option<&mut BTreeMap<String, f64>> {
        match who {
            Who::Player => Some(&mut self.world.hero.immune_until),
            Who::Npc(uid) => {
                let k = self.member_save_index(uid)?;
                Some(&mut self.world.companions[k].sheet.immune_until)
            }
        }
    }

    /// Whether `who` catches contagions: the hero and the party's members (on this map), no one else.
    fn catches(&self, who: Who) -> bool {
        match who {
            Who::Player => true,
            Who::Npc(uid) => self.member_save_index(uid).is_some(),
        }
    }

    /// A party member's name in the toasts (None: the hero).
    fn patient_name(&self, who: Who) -> Option<String> {
        let Who::Npc(uid) = who else { return None };
        self.uid_index(uid).map(|i| self.display_name(i))
    }

    /// The conditions of `who` a contagion gives and takes.
    fn patient_effects_mut(&mut self, who: Who) -> Option<&mut Vec<ActiveCondition>> {
        self.who_conditions_mut(who)
    }

    fn patient_effect(&mut self, who: Who, spec: &ConditionSpec) {
        match who {
            Who::Player => self.apply_player_effect(spec),
            Who::Npc(uid) => {
                if let Some(i) = self.uid_index(uid) {
                    self.apply_entity_effect(i, spec);
                }
            }
        }
    }

    /// `who`'s saving throw against a contagion (its own: a member's from its stat block).
    fn disease_save(&mut self, who: Who, def: &DiseaseDef, dc: i32) -> bool {
        self.who_check(who, def.save.id(), dc.max(1), true).is_some_and(|r| r.success == Some(true))
    }

    /// The party members on this map, by their uids.
    fn member_uids_here(&self) -> Vec<u32> {
        self.members_here().into_iter().map(|(i, _)| self.loaded.entities[i].uid).collect()
    }

    /// `who` meets contagion `id`: its saving throw (when `save` and it has a DC), then it
    /// waits for its onset. Nothing when it has it already or is immune to it, or is no one who catches contagions.
    pub(super) fn expose_disease(&mut self, who: Who, id: &str, save: bool) {
        let Some(def) = self.disease_def(id) else {
            eprintln!("[events] Expose to contagion: no contagion '{id}'");
            return;
        };
        if !self.catches(who) || self.diseases_of(who).iter().any(|d| d.id == id) || self.immune_to(who, id) {
            return;
        }
        if save && def.dc > 0 && self.disease_save(who, &def, def.dc) {
            return;
        }
        self.catch_disease(who, &def);
    }

    /// Whether `who` can't catch contagion `id` now (it ended not long ago: Cackle Fever's year).
    fn immune_to(&self, who: Who, id: &str) -> bool {
        let until = match who {
            Who::Player => self.world.hero.immune_until.get(id),
            Who::Npc(uid) => self.member_save_index(uid).and_then(|k| self.world.companions[k].sheet.immune_until.get(id)),
        };
        until.is_some_and(|t| self.world.total_hours() < *t)
    }

    /// `who` has caught `def` (a failed save): it waits for its onset.
    pub(super) fn catch_disease(&mut self, who: Who, def: &DiseaseDef) {
        if !self.catches(who) || self.diseases_of(who).iter().any(|d| d.id == def.id) || self.immune_to(who, &def.id) {
            return;
        }
        let rolled = if def.onset.is_empty() { 0 } else { crate::srd::Expr::parse(&def.onset).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0) };
        let onset = self.world.total_hours() + def.onset_hours(rolled);
        if let Some(list) = self.diseases_mut(who) {
            list.push(ActiveDisease::new(def, onset));
        }
        // (No onset: the effects show at once.)
        self.update_diseases_of(who);
    }

    /// Ends `who`'s contagion `id` ("" = every one): its condition and lost hit point maximum
    /// go; its exhaustion stays for rests to take away. One that grants immunity can't be caught
    /// again for its days.
    pub(super) fn cure_disease(&mut self, who: Who, id: &str) -> bool {
        let Some(list) = self.diseases_mut(who) else { return false };
        let (gone, kept): (Vec<ActiveDisease>, Vec<ActiveDisease>) = std::mem::take(list).into_iter().partition(|d| id.is_empty() || d.id == id);
        *list = kept;
        let now = self.world.total_hours();
        let name = self.patient_name(who);
        for a in &gone {
            self.end_symptoms(who, a);
            let Some(def) = self.disease_def(&a.id) else { continue };
            if def.immunity_days > 0 && a.sick {
                if let Some(m) = self.immunities_mut(who) {
                    m.insert(def.id.clone(), now + def.immunity_days as f64 * 24.0);
                }
            }
            if a.sick {
                let said = crate::lang::tr_ui("{} has ended.").replacen("{}", &crate::lang::tr(&def.name), 1);
                self.ui.toast(match &name {
                    Some(n) => format!("{n}: {said}"),
                    None => said,
                });
            }
        }
        !gone.is_empty()
    }

    /// One contagion of `who`'s ends (a Cure spell part with *Contagion*): the sick one first.
    pub(super) fn cure_one_disease(&mut self, who: Who) -> bool {
        let list = self.diseases_of(who);
        let id = list.iter().find(|d| d.sick).or(list.first()).map(|d| d.id.clone());
        id.is_some_and(|id| self.cure_disease(who, &id))
    }

    /// Magic ended condition `c` on `who`: the contagions whose condition it is and that end
    /// with it end too (Sight Rot: Heal, Lesser Restoration).
    pub(super) fn condition_ended_by_magic(&mut self, who: Who, c: Condition) {
        let ids: Vec<String> = self.diseases_of(who).iter().filter(|a| a.sick).filter_map(|a| self.project.db.disease(&a.id)).filter(|d| d.ends_with_condition && d.condition == Some(c)).map(|d| d.id.clone()).collect();
        for id in ids {
            self.cure_disease(who, &id);
        }
    }

    fn end_symptoms(&mut self, who: Who, a: &ActiveDisease) {
        let Some(def) = self.disease_def(&a.id) else { return };
        if let Some(c) = def.condition.filter(|_| a.sick) {
            if let Some(l) = self.patient_effects_mut(who) {
                conditions::remove(l, c);
            }
        }
        // (A member's hit point maximum comes back; the hero's is counted from the list: `player_max_hp`.)
        if let (Who::Npc(uid), true) = (who, a.hp_lost > 0) {
            if let Some(i) = self.uid_index(uid) {
                self.loaded.entities[i].max_hp += a.hp_lost;
                self.sync_companion_hp(i);
            }
        }
    }

    /// Every frame (cheap): onsets, the hit point maximum a contagion takes every 24 hours, and the
    /// saves of those fought off at dawn; the hero's and each party member's here.
    pub(super) fn update_diseases(&mut self) {
        self.update_diseases_of(Who::Player);
        for uid in self.member_uids_here() {
            self.update_diseases_of(Who::Npc(uid));
        }
    }

    /// [`Game::update_diseases`] for one of the party.
    fn update_diseases_of(&mut self, who: Who) {
        if self.diseases_of(who).is_empty() {
            return;
        }
        let now = self.world.total_hours();
        let name = self.patient_name(who);
        for k in 0..self.diseases_of(who).len() {
            let Some(a) = self.diseases_of(who).get(k).cloned() else { return };
            let Some(def) = self.disease_def(&a.id) else { continue };
            if !a.sick && now >= a.onset_at {
                if let Some(d) = self.diseases_mut(who).and_then(|l| l.get_mut(k)) {
                    d.sick = true;
                    d.last_loss = Some(now);
                    d.last_dawn = Some(dawn_of(now));
                }
                let disease = crate::lang::tr(&def.name);
                self.ui.toast(match &name {
                    Some(n) => crate::lang::tr_ui("{} feels sick: {}.").replacen("{}", n, 1).replacen("{}", &disease, 1),
                    None => crate::lang::tr_ui("You feel sick: {}.").replacen("{}", &disease, 1),
                });
                if def.exhaustion > 0 {
                    self.patient_effect(who, &ConditionSpec { level: def.exhaustion, ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
                }
                if let Some(c) = def.condition {
                    self.patient_effect(who, &ConditionSpec::new(c, 0.0));
                }
                continue;
            }
            // Daily at dawn: the save of its course (Sewer Plague), once for each dawn passed.
            if a.sick && def.at_dawn {
                let dawn = dawn_of(now);
                let last = a.last_dawn.unwrap_or(dawn);
                if dawn > last {
                    if let Some(d) = self.diseases_mut(who).and_then(|l| l.get_mut(k)) {
                        d.last_dawn = Some(dawn);
                    }
                    for _ in 0..(dawn - last).min(30) {
                        if !self.diseases_of(who).iter().any(|d| d.id == def.id) {
                            break;
                        }
                        self.course_save(who, &def.id);
                    }
                    // (It may have ended: the list changed.)
                    return;
                }
            }
            // Every 24 hours the hit point maximum drops; at 0 the one who has it dies.
            if a.sick && !def.max_hp_loss.is_empty() && a.last_loss.is_some_and(|t| now - t >= 24.0) {
                let lost = crate::srd::Expr::parse(&def.max_hp_loss).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0).max(1);
                let disease = crate::lang::tr(&def.name);
                // (The hero's whole maximum before this loss: `player_max_hp` counts the losses.)
                let raw = if who == Who::Player { self.player_max_hp() + self.disease_hp_lost() } else { 0 };
                if let Some(d) = self.diseases_mut(who).and_then(|l| l.get_mut(k)) {
                    d.hp_lost += lost;
                    d.last_loss = d.last_loss.map(|t| t + 24.0);
                }
                match who {
                    Who::Player => {
                        let left = raw - self.disease_hp_lost();
                        self.ui.toast(crate::lang::tr_ui("{} weakens you: -{} hit point maximum.").replacen("{}", &disease, 1).replacen("{}", &lost.to_string(), 1));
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
                    Who::Npc(uid) => {
                        let Some(i) = self.uid_index(uid) else { return };
                        self.ui.toast(crate::lang::tr_ui("{} weakens {}: -{} hit point maximum.").replacen("{}", &disease, 1).replacen("{}", name.as_deref().unwrap_or_default(), 1).replacen("{}", &lost.to_string(), 1));
                        let e = &mut self.loaded.entities[i];
                        e.max_hp -= lost;
                        if e.max_hp <= 0 {
                            e.max_hp = 0;
                            e.hp = 0;
                            self.member_dies(i, true);
                            return;
                        }
                        e.hp = e.hp.min(e.max_hp);
                        self.sync_companion_hp(i);
                    }
                }
            }
        }
    }

    /// One save of `who`'s contagion `id`'s course and what it does (more or less exhaustion, a success
    /// counted, its end).
    fn course_save(&mut self, who: Who, id: &str) {
        let Some(k) = self.diseases_of(who).iter().position(|d| d.id == id) else { return };
        let mut a = self.diseases_of(who)[k].clone();
        let Some(def) = self.disease_def(&a.id) else { return };
        if !a.sick || def.course == Course::None {
            return;
        }
        let saved = self.disease_save(who, &def, a.dc);
        let out = a.rest(&def, saved, conditions::exhaustion(self.who_conditions(who)));
        let name = crate::lang::tr(&def.name);
        let member = self.patient_name(who);
        let say = |line: String| match &member {
            Some(n) => format!("{n}: {line}"),
            None => line,
        };
        let exhaustion = def.course == Course::Exhaustion;
        match out {
            RestOutcome::Cured => {
                if exhaustion {
                    if let Some(l) = self.patient_effects_mut(who) {
                        conditions::lower_exhaustion(l, 1);
                    }
                }
                if let Some(d) = self.diseases_mut(who).and_then(|l| l.get_mut(k)) {
                    *d = a;
                }
                self.cure_disease(who, &def.id);
                return;
            }
            RestOutcome::Better => {
                if exhaustion {
                    if let Some(l) = self.patient_effects_mut(who) {
                        conditions::lower_exhaustion(l, 1);
                    }
                }
                self.ui.toast(say(crate::lang::tr_ui("{} eases.").replacen("{}", &name, 1)));
            }
            RestOutcome::Worse => {
                if exhaustion {
                    self.patient_effect(who, &ConditionSpec::new(Condition::Exhaustion, 0.0));
                }
                self.ui.toast(say(crate::lang::tr_ui("{} gets worse.").replacen("{}", &name, 1)));
            }
            RestOutcome::Stays => {}
        }
        if let Some(d) = self.diseases_mut(who).and_then(|l| l.get_mut(k)) {
            *d = a;
        }
    }

    /// After a long rest: each sick contagion's save of its course (not those fought at dawn), `who`'s.
    pub(super) fn rest_diseases(&mut self, who: Who) {
        let ids: Vec<String> = self.diseases_of(who).iter().filter(|a| a.sick).filter(|a| self.project.db.disease(&a.id).is_some_and(|d| !d.at_dawn && d.course != Course::None)).map(|a| a.id.clone()).collect();
        for id in ids {
            self.course_save(who, &id);
        }
    }

    fn sick_with(&self, who: Who) -> Vec<DiseaseDef> {
        self.diseases_of(who).iter().filter(|d| d.sick).filter_map(|d| self.disease_def(&d.id)).collect()
    }

    /// A contagion keeps `who`'s exhaustion: long rests don't lower it.
    pub(super) fn disease_keeps_exhaustion(&self, who: Who) -> bool {
        self.sick_with(who).iter().any(|d| d.keeps_exhaustion)
    }

    /// Long rests give `who` no hit points.
    pub(super) fn disease_blocks_rest_healing(&self, who: Who) -> bool {
        self.sick_with(who).iter().any(|d| d.no_natural_healing || d.no_rest_healing)
    }

    /// What hit dice heal `who`: all, half (Sewer Plague) or nothing (only magic heals).
    pub(super) fn disease_hit_dice_heal(&self, who: Who, gain: i32) -> i32 {
        let sick = self.sick_with(who);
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
        self.world.hero.diseases.iter().map(|d| d.hp_lost).sum()
    }

    /// The hit point maximum party member `uid`'s contagions took (its record's).
    pub(super) fn member_disease_hp_lost(&self, uid: u32) -> i32 {
        self.diseases_of(Who::Npc(uid)).iter().map(|d| d.hp_lost).sum()
    }

    /// `who` was hurt by damage of `kinds`: a contagion's fit (Cackle Fever's laughter) unless a
    /// save at its DC; damage only of the fit's own type (psychic) starts none, and a fit that
    /// asks for exhaustion needs an Exhaustion level.
    pub(super) fn disease_fit(&mut self, who: Who, kinds: &[Option<DamageType>]) {
        if self.in_disease_fit || self.diseases_of(who).is_empty() {
            return;
        }
        let exhausted = conditions::exhaustion(self.who_conditions(who)) > 0;
        let fits: Vec<(DiseaseDef, i32)> = self.diseases_of(who).iter().filter(|a| a.sick).filter_map(|a| self.disease_def(&a.id).filter(|d| d.when_hurt.is_some()).map(|d| (d, a.dc))).collect();
        let name = self.patient_name(who);
        for (def, dc) in fits {
            let Some(w) = def.when_hurt.clone() else { continue };
            if (w.exhausted && !exhausted) || (!kinds.is_empty() && kinds.iter().all(|k| k.is_some() && *k == w.damage_type)) {
                continue;
            }
            if self.disease_save(who, &def, dc) {
                continue;
            }
            // (Its own damage doesn't start another fit.)
            self.in_disease_fit = true;
            let disease = crate::lang::tr(&def.name);
            self.ui.toast(match &name {
                Some(n) => crate::lang::tr_ui("{} seizes {}!").replacen("{}", &disease, 1).replacen("{}", n, 1),
                None => crate::lang::tr_ui("{} seizes you!").replacen("{}", &disease, 1),
            });
            if !w.damage.is_empty() {
                let n = crate::srd::Expr::parse(&w.damage).map(|e| e.roll(&crate::srd::dice::NoMods).total as i32).unwrap_or(0).max(1);
                match who {
                    Who::Player => self.hurt_player_by(n, w.damage_type),
                    Who::Npc(uid) => {
                        if let Some(i) = self.uid_index(uid) {
                            self.strike_entity(i, n, super::combat::Blow { damage_type: w.damage_type, ..Default::default() });
                        }
                    }
                }
            }
            let up = match who {
                Who::Player => self.hp() > 0,
                Who::Npc(uid) => self.uid_index(uid).is_some_and(|i| self.loaded.entities[i].hp > 0),
            };
            if let Some(c) = w.condition.filter(|_| up) {
                self.patient_effect(who, &ConditionSpec::new(c, w.seconds));
            }
            self.in_disease_fit = false;
        }
    }

    /// The names of party member `uid`'s contagions whose effects show (its window's row, the badge over its head).
    pub(super) fn member_sick_with(&self, uid: u32) -> Vec<String> {
        self.sick_with(Who::Npc(uid)).into_iter().map(|d| crate::lang::tr(&d.name)).collect()
    }

    /// `diseases=` for status: `id:onset@HOURS` (incubating) or `id:sick:DC/SUCCESSES/-HP`.
    pub(super) fn diseases_status(&self) -> String {
        self.diseases_list(Who::Player)
    }

    fn diseases_list(&self, who: Who) -> String {
        let list = self.diseases_of(who);
        if list.is_empty() {
            return "-".into();
        }
        let now = self.world.total_hours();
        list.iter().map(|d| if d.sick { format!("{}:sick:{}/{}/-{}", d.id, d.dc, d.successes, d.hp_lost) } else { format!("{}:onset@{:.1}", d.id, (d.onset_at - now).max(0.0)) }).collect::<Vec<_>>().join(",")
    }

    /// `memberdiseases=` for status: each party member here with its contagions as `diseases=` says the hero's,
    /// `NAME[id:sick:DC/SUCCESSES/-HP,…]` (`NAME[-]` without), a member a `;`; `-` without members.
    pub(super) fn member_diseases_status(&self) -> String {
        let said: Vec<String> = self
            .members_here()
            .into_iter()
            .map(|(i, _)| {
                let e = &self.loaded.entities[i];
                format!("{}[{}]", if e.name.is_empty() { &e.def } else { &e.name }, self.diseases_list(Who::Npc(e.uid)))
            })
            .collect();
        if said.is_empty() {
            "-".into()
        } else {
            said.join(";")
        }
    }
}
