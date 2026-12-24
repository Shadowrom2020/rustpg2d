//! A party member's own state, as the hero's (0.44): its hit dice (spent in the short rest's window, all back after a long
//! rest), the long rest's whole effect, its own food and water and march (the survival rules). Its conditions, temporary
//! hit points and weapon's poison are kept in `Companion` (`companions.rs` writes them when the map is left or the game
//! saved, and puts them back on the member when it is made again). Members don't heal by themselves: hit points come
//! back by rests, hit dice and healing only, and its magical contagions (`diseases.rs`) hold them back as the hero's.

use super::who::Who;
use super::Game;
use crate::srd::{Ability, Condition, ConditionSpec};

impl Game {
    /// The party members on this map as the rests and the survival rules count them: (entity index, save index).
    /// Summoned creatures are no members.
    pub(super) fn members_here(&self) -> Vec<(usize, usize)> {
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()) && !self.loaded.entities[i].gone)
            .filter_map(|i| Some((i, self.member_save_index(self.loaded.entities[i].uid)?)))
            .collect()
    }

    /// Party member `uid`'s hit dice by their sides, the largest first: (sides, how many). With a class, its classes'
    /// dice by their levels (as the hero's); without one, its stat block's hit dice (`2d8+2`: two d8), else a d8 for each
    /// level of its definition.
    pub(super) fn member_hit_dice_pool(&self, uid: u32) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for (hc, l) in self.member_classes(uid) {
            let die = self.project.db.class(&hc.class).map_or(8, |c| c.hit_die);
            match v.iter_mut().find(|x| x.0 == die) {
                Some(x) => x.1 += l,
                None => v.push((die, l)),
            }
        }
        if v.is_empty() {
            let e = self.loaded.entities.iter().find(|e| e.uid == uid);
            match e.and_then(|e| self.stat_block(e)).and_then(|b| stat_block_dice(&b.hit_dice)) {
                Some(d) => v.push(d),
                None => v.push((8, e.and_then(|e| self.project.db.character(&e.def)).map_or(1, |d| d.level.max(1)))),
            }
        }
        v.sort_by_key(|d| std::cmp::Reverse(d.0));
        v
    }

    /// Party member `uid`'s hit dice left by their sides (the largest first).
    pub(super) fn member_hit_dice_left(&self, uid: u32) -> Vec<(u32, u32)> {
        let spent = self.member_save_index(uid).map(|k| self.world.companions[k].sheet.hit_dice_spent.clone()).unwrap_or_default();
        self.member_hit_dice_pool(uid).into_iter().map(|(d, n)| (d, n.saturating_sub(spent.get(&d).copied().unwrap_or(0)))).collect()
    }

    /// Party member `uid`'s hit dice: (left, all).
    pub(super) fn member_hit_dice_count(&self, uid: u32) -> (u32, u32) {
        let all = self.member_hit_dice_pool(uid).iter().map(|d| d.1).sum();
        (self.member_hit_dice_left(uid).iter().map(|d| d.1).sum(), all)
    }

    /// `who`'s hit dice as the sheet and the short rest show them: `2/3 d10`, several dice `d10 1/2, d6 1/1`.
    pub(super) fn who_hit_dice_shown(&self, who: Who) -> String {
        let Some(uid) = who.npc() else { return self.hit_dice_shown(self.world.player_level()) };
        let (pool, left) = (self.member_hit_dice_pool(uid), self.member_hit_dice_left(uid));
        let of = |d: u32| left.iter().find(|x| x.0 == d).map_or(0, |x| x.1);
        if pool.len() < 2 {
            return pool.first().map_or(String::new(), |(d, n)| crate::lang::dice(&format!("{}/{n} d{d}", of(*d))));
        }
        crate::lang::dice(&pool.iter().map(|(d, n)| format!("d{d} {}/{n}", of(*d))).collect::<Vec<_>>().join(", "))
    }

    /// Whether party member `uid` can spend a hit die now: one left, hurt, on its feet and in its own shape.
    pub(super) fn member_can_spend_hit_die(&self, uid: u32) -> bool {
        let (hp, max) = self.who_hp(Who::of(uid));
        hp > 0 && hp < max && self.member_shape(Who::of(uid)).is_none() && self.member_hit_dice_count(uid).0 > 0
    }

    /// Party member `uid` spends a hit die (its largest left): the die + its CON modifier (at least 0) hit points, into the
    /// roll log under its name. The hit points it gained (None: it couldn't).
    pub(super) fn member_spend_hit_die(&mut self, uid: u32) -> Option<i32> {
        if !self.member_can_spend_hit_die(uid) {
            return None;
        }
        let die = self.member_hit_dice_left(uid).into_iter().find(|d| d.1 > 0)?.0;
        let k = self.member_save_index(uid)?;
        *self.world.companions[k].sheet.hit_dice_spent.entry(die).or_default() += 1;
        let con = self.who_mod(Who::of(uid), Ability::Con);
        let expr = format!("1d{die}{con:+}");
        let rolled = crate::srd::Expr::parse(&expr).map(|e| e.roll(&crate::srd::dice::NoMods)).ok()?;
        let mut rec = crate::srd::RollRecord::plain(&expr, &rolled);
        rec.label = format!("{}: {} {expr}", self.who_name(Who::of(uid)), crate::lang::tr_ui("Hit dice"));
        self.world.log_roll(rec);
        // (A contagion halves it, or lets only magic heal, as the hero's.)
        let gain = self.disease_hit_dice_heal(Who::of(uid), rolled.total.max(0) as i32);
        let i = self.who_index(Who::of(uid))?;
        let e = &mut self.loaded.entities[i];
        e.hp = (e.hp + gain).min(e.max_hp);
        self.sync_companion_hp(i);
        Some(gain)
    }

    /// A long rest's effect on the party members, as the hero's (SRD 5.2.1, *Long Rest*): hit points full, temporary hit
    /// points gone, all the hit dice back, one level of exhaustion less (with food and water counting only after eating
    /// and drinking that day); the conditions with a duration run on by the hours rested. A member down at 0 hit points
    /// gets none of it (a long rest needs 1 hit point to start) but its conditions' hours pass. Members elsewhere (not on
    /// this map) are rested too, from their saved record.
    pub(super) fn members_long_rest(&mut self, hours: f32) {
        let food = self.project.config.rules.food_water;
        let heal = self.combat.enabled();
        let here = self.members_here();
        for &(i, k) in &here {
            // (In a beast's shape its own hit points come back with its own shape: `shapes.rs` keeps them.)
            let uid = self.loaded.entities[i].uid;
            let shaped = self.loaded.entities[i].shape.is_some() || self.member_shape(Who::of(uid)).is_some();
            // (Its contagions, as the hero's: one can keep its exhaustion, or its natural healing away.)
            let (keeps, blocks) = (self.disease_keeps_exhaustion(Who::of(uid)), self.disease_blocks_rest_healing(Who::of(uid)));
            let c = &mut self.world.companions[k];
            let fed = c.sheet.survival.fed();
            c.sheet.survival.rested();
            crate::srd::conditions::pass_hours(&mut c.sheet.effects, hours);
            let e = &mut self.loaded.entities[i];
            let down = e.hp <= 0 || e.companion.as_ref().is_some_and(|l| l.down.is_some());
            if down {
                continue;
            }
            if heal && !shaped && !blocks {
                e.hp = e.max_hp;
            }
            let c = &mut self.world.companions[k];
            if (!food || fed) && !keeps {
                crate::srd::conditions::lower_exhaustion(&mut c.sheet.effects, 1);
            }
            c.sheet.temp_hp = 0;
            c.sheet.hit_dice_spent.clear();
            self.sync_companion_hp(i);
        }
        let on_map: Vec<usize> = here.iter().map(|m| m.1).collect();
        let db = &self.project.db;
        for (_, c) in self.world.companions.iter_mut().enumerate().filter(|(k, _)| !on_map.contains(k)) {
            // (Its contagions, as the hero's.)
            let sick: Vec<&crate::diseases::DiseaseDef> = c.sheet.diseases.iter().filter(|d| d.sick).filter_map(|d| db.disease(&d.id)).collect();
            let (keeps, blocks) = (sick.iter().any(|d| d.keeps_exhaustion), sick.iter().any(|d| d.no_natural_healing || d.no_rest_healing));
            let fed = c.sheet.survival.fed();
            c.sheet.survival.rested();
            crate::srd::conditions::pass_hours(&mut c.sheet.effects, hours);
            if c.down.is_some() || c.hp == Some(0) {
                continue;
            }
            if (!food || fed) && !keeps {
                crate::srd::conditions::lower_exhaustion(&mut c.sheet.effects, 1);
            }
            if heal && !blocks {
                c.hp = None;
            }
            (c.sheet.temp_hp, c.sheet.hit_dice_spent) = (0, Default::default());
        }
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
            while day < today && self.game_over.is_none() && self.loaded.entities[i].hp > 0 {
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
            if self.loaded.entities[i].hp <= 0 {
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

/// A stat block's hit dice as (sides, how many): `2d8+2` = (8, 2); None when it names none.
fn stat_block_dice(text: &str) -> Option<(u32, u32)> {
    let t = text.trim();
    let (n, rest) = t.split_once(['d', 'D'])?;
    let n: u32 = n.trim().parse().ok().filter(|n| *n > 0)?;
    let sides: u32 = rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok().filter(|s| *s > 0)?;
    Some((sides, n))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_stat_blocks_hit_dice_are_read() {
        assert_eq!(super::stat_block_dice("2d8+2"), Some((8, 2)));
        assert_eq!(super::stat_block_dice("11d10 + 33"), Some((10, 11)));
        assert_eq!(super::stat_block_dice("1d6"), Some((6, 1)));
        assert_eq!(super::stat_block_dice(""), None);
        assert_eq!(super::stat_block_dice("d8"), None);
    }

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
