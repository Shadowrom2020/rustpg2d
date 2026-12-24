//! A party member's survival rules (0.44): its own food and water, its march. What else is its own as the hero's stands on
//! its sheet (`Game::sheet`) and is asked by `Who`: hit points and hit dice (`hitpoints.rs`), conditions, temporary hit
//! points, the weapon's poison. Members don't heal by themselves: hit points come back by rests, hit dice and healing
//! only, and its magical contagions (`diseases.rs`) hold them back as the hero's.

use super::who::Who;
use super::Game;
use crate::srd::{Condition, ConditionSpec};

impl Game {
    /// The party members on this map as the rests and the survival rules count them: (entity index, save index).
    /// Summoned creatures are no members.
    pub(super) fn members_here(&self) -> Vec<(usize, usize)> {
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()) && !self.loaded.entities[i].gone)
            .filter_map(|i| Some((i, self.member_save_index(self.loaded.entities[i].uid)?)))
            .collect()
    }

    // ------------------------------------------------------------------ food and water

    /// Party member `uid` eats `food` and drinks `water` days' worth (*Eat / drink* on an item it used from its own bag).
    pub(super) fn nourish_member(&mut self, uid: u32, food: f32, water: f32) {
        let Some(k) = self.member_save_index(uid) else {
            self.nourish(food, water);
            return;
        };
        let s = &mut self.world.companions[k].sheet.survival;
        s.food += food.max(0.0);
        s.water += water.max(0.0);
    }

    /// Once a frame, beside the hero's: the end of each day that passed for each party member here, by its own food and
    /// water (when they count), its own CON save and exhaustion. A member counts from the day it joined, which it has
    /// eaten and drunk for.
    pub(super) fn update_members_survival(&mut self) {
        let today = self.world.day;
        let on = self.project.config.rules.food_water && !self.on_title();
        for (i, k) in self.members_here() {
            let s = &mut self.world.companions[k].sheet.survival;
            let Some(mut day) = s.day.filter(|_| on) else {
                if on {
                    (s.food, s.water) = (s.food.max(1.0), s.water.max(1.0));
                }
                s.day = Some(today);
                continue;
            };
            if day >= today {
                continue;
            }
            let uid = self.loaded.entities[i].uid;
            let name = self.display_name(i);
            while day < today && self.game_over.is_none() && self.hp_of(&self.loaded.entities[i]) > 0 {
                day += 1;
                let end = self.world.companions[k].sheet.survival.end_day();
                let mut levels = end.exhaustion;
                if end.food_save && !self.who_check(Who::of(uid), "con", 10, true).is_some_and(|r| r.success == Some(true)) {
                    levels += 1;
                }
                if end.hungry {
                    self.ui.toast(crate::lang::tr_ui("{} goes hungry.").replacen("{}", &name, 1));
                }
                if end.thirsty {
                    self.ui.toast(crate::lang::tr_ui("{} is parched.").replacen("{}", &name, 1));
                }
                if levels > 0 {
                    self.member_exhaustion(i, levels);
                }
                self.world.companions[k].sheet.survival.day = Some(day);
            }
            self.world.companions[k].sheet.survival.day = Some(today.max(day));
        }
    }

    /// `hours` more on the march for the party members here, beside the hero's (`march_hours`): each one's own CON saves
    /// past eight hours.
    pub(super) fn members_march(&mut self, hours: f32) {
        for (i, k) in self.members_here() {
            if self.hp_of(&self.loaded.entities[i]) <= 0 {
                continue;
            }
            self.world.companions[k].sheet.survival.march += hours;
            let uid = self.loaded.entities[i].uid;
            for dc in self.world.companions[k].sheet.survival.march_saves_due() {
                if !self.who_check(Who::of(uid), "con", dc, true).is_some_and(|r| r.success == Some(true)) {
                    let name = self.display_name(i);
                    self.ui.toast(crate::lang::tr_ui("The march wears {} out.").replacen("{}", &name, 1));
                    self.member_exhaustion(i, 1);
                }
            }
        }
    }

    /// Gives party member `i` `levels` of exhaustion.
    fn member_exhaustion(&mut self, i: usize, levels: u8) {
        let mut spec = ConditionSpec::new(Condition::Exhaustion, 0.0);
        spec.level = levels;
        self.apply_entity_effect(i, &spec);
    }

    /// `membersurvival=` for status: each party member's food and water today and its days unfed (`fen:food:1.00
    /// water:0.50 unfed:0`, a member a comma), its march with that rule on; `-` without members or with both rules off.
    pub(super) fn member_survival_status(&self) -> String {
        let r = &self.project.config.rules;
        if !r.food_water && !r.forced_march {
            return "-".into();
        }
        let said: Vec<String> = self
            .members_here()
            .into_iter()
            .map(|(i, k)| {
                let e = &self.loaded.entities[i];
                let s = &self.world.companions[k].sheet.survival;
                let mut parts = Vec::new();
                if r.food_water {
                    parts.push(format!("food:{:.2} water:{:.2} unfed:{}", s.food, s.water, s.unfed));
                }
                if r.forced_march {
                    parts.push(format!("march:{:.1}h", s.march));
                }
                format!("{}:{}", if e.name.is_empty() { &e.def } else { &e.name }, parts.join(" "))
            })
            .collect();
        if said.is_empty() {
            "-".into()
        } else {
            said.join(",")
        }
    }
}

#[cfg(test)]
mod tests {
    /// A member's own state goes into a save and comes back the same; a record without a sheet reads with
    /// nothing spent, no conditions and no food counted.
    #[test]
    fn a_members_own_state_is_saved() {
        use crate::srd::{conditions, Condition, ConditionSpec};
        let mut c = crate::state::Companion { map: "village".into(), uid: 7, name: "fen".into(), sheet: crate::character::CharacterState { temp_hp: 5, ..Default::default() }, ..Default::default() };
        c.sheet.hit_dice_spent.insert(6, 1);
        conditions::apply(&mut c.sheet.effects, &ConditionSpec::new(Condition::Poisoned, 30.0));
        c.sheet.coating = Some(crate::srd::poisons::Coating { poison: "poison-basic-vial".into(), ..Default::default() });
        c.sheet.survival.food = 0.5;
        let text = ron::to_string(&c).unwrap();
        let back: crate::state::Companion = ron::from_str(&text).unwrap();
        assert_eq!(back, c, "{text}");
        let old: crate::state::Companion = ron::from_str("(map: \"village\", uid: 7, number: 0)").unwrap();
        assert!(old.sheet.hit_dice_spent.is_empty() && old.sheet.effects.is_empty() && old.sheet.coating.is_none() && old.sheet.temp_hp == 0 && old.sheet.survival == Default::default());
    }
}
