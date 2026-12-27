//! The survival rules in play (`srd/survival.rs`), the same for the hero and every party member on the map: the load
//! (always: the carrying capacity), food and water at the end of each day and the forced march (each an option of the
//! *Rules* settings page), by each one's own sheet, saves and exhaustion; the travel pace's checks.

use super::who::Who;
use super::Game;
use crate::srd::survival::{capacity, capacity_sized, Load, Survival};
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

    /// The hero and the party members on this map ([`Game::members_here`]).
    pub(super) fn party_here(&self) -> Vec<Who> {
        std::iter::once(Who::HERO).chain(self.members_here().into_iter().map(|(i, _)| self.loaded.entities[i].who())).collect()
    }

    /// Pounds the hero carries.
    pub(super) fn carried_weight(&self) -> f32 {
        self.carried_by(Who::HERO)
    }

    /// Pounds `who` carries: the bag's stacks and what they wear and hold (the purse holds a
    /// value, not coins: it weighs nothing).
    pub(super) fn carried_by(&self, who: Who) -> f32 {
        let db = &self.project.db;
        self.bag(who).into_iter().chain(self.gear(who).into_iter().flat_map(|g| g.stacks())).map(|s| db.item(&s.item).map_or(0.0, |d| d.weight * s.count as f32)).sum()
    }

    /// The hero's load now (worked out once a frame by [`Game::refresh_load`]).
    pub(super) fn hero_load(&self) -> Load {
        self.moves.load
    }

    /// Once a frame: the load, and the travel pace checks read; each party member's load (its own items against its own
    /// capacity: what one carries never counts for another).
    pub(super) fn refresh_load(&mut self) {
        let weight = self.carried_weight();
        // (What floats beside the hero, a Floating Disk's 500 pounds, weighs nothing.)
        let load = Load::of((weight - crate::srd::conditions::carries_more(&self.world.hero.effects)).max(0.0), self.world.person.abilities.score(Ability::Str));
        self.moves.carried = weight;
        self.moves.load = load;
        self.world.person.training.pace = self.hero_pace();
        for i in 0..self.loaded.entities.len() {
            if !self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()) {
                continue;
            }
            let (carried, cap) = (self.carried_by(self.loaded.entities[i].who()), self.member_capacity(i));
            let load = Load::within(carried, cap);
            let Some(l) = self.loaded.entities[i].companion.as_mut() else { continue };
            // (Over twice its capacity now, not before: it says so once, as the hero's "You carry too much to move.")
            let told = l.capacity > 0.0 && l.load != Load::Over && load == Load::Over;
            (l.carried, l.capacity, l.load) = (carried, cap, load);
            if told {
                let name = self.display_name(i);
                self.ui.toast(crate::lang::tr_ui("{} carries too much to move.").replacen("{}", &name, 1));
            }
        }
    }

    /// The hero's carrying capacity: its STR, and what a boon carries for it (a Floating Disk).
    pub(super) fn hero_capacity(&self) -> f32 {
        capacity(self.world.person.abilities.score(Ability::Str)) + crate::srd::conditions::carries_more(&self.world.hero.effects)
    }

    /// Party member `i`'s carrying capacity: its own STR and size (its stat block, a member with a class as its levels
    /// raised it; without one the SRD's commoner).
    pub(super) fn member_capacity(&self, i: usize) -> f32 {
        let b = self.who_block(self.loaded.entities[i].who()).unwrap_or_else(crate::srd::commoner);
        capacity_sized(b.abilities.score(Ability::Str), b.size) + crate::srd::conditions::carries_more(self.who_conditions(self.loaded.entities[i].who()))
    }

    /// Party member `i`'s pounds carried, its capacity and the load they make, worked out now (the window, `status`,
    /// scripts: the frame's [`Game::refresh_load`] may not have run since its items changed).
    pub(super) fn member_load(&self, i: usize) -> (f32, f32, Load) {
        let (carried, cap) = (self.carried_by(self.loaded.entities[i].who()), self.member_capacity(i));
        (carried, cap, Load::within(carried, cap))
    }

    /// What each party member on the map carries, for scripts (`item_count(item, who)`, `carried_weight(who)`,
    /// `carrying_capacity(who)`).
    pub(super) fn members_carry(&self) -> Vec<crate::script::MemberCarry> {
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()))
            .map(|i| {
                let e = &self.loaded.entities[i];
                let (carried, capacity, _) = self.member_load(i);
                let items = self.bag_of(e).into_iter().chain(self.gear_of(e).stacks()).map(|s| (s.item.clone(), s.count)).collect();
                crate::script::MemberCarry { uid: e.uid, name: e.name.clone(), items, carried, capacity, features: self.who_features(Who::of(e.uid)), spell_dc: self.spell_dc(Who::of(e.uid)) }
            })
            .collect()
    }

    /// The load `who` carries: the hero's, a party member's (its own); anyone else carries nothing that slows it.
    pub(super) fn who_load(&self, who: Who) -> Load {
        match who.npc() {
            None => self.moves.load,
            Some(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()).map_or(Load::Light, |l| l.load),
        }
    }

    /// The travel pace the hero moves at (SRD 5.2.1): sneaking slow, running fast, walking normal; standing still none
    /// (in a fight there is no pace).
    pub(super) fn hero_pace(&self) -> crate::srd::check::Pace {
        use crate::srd::check::Pace;
        if self.fight.is_some() {
            Pace::Still
        } else if self.sneaking() {
            Pace::Slow
        } else if self.hero_fast_pace() {
            Pace::Fast
        } else if self.player().moving {
            Pace::Normal
        } else {
            Pace::Still
        }
    }

    /// What the load leaves of walking speed (1 = unhindered, 0 = can't move).
    pub(super) fn load_factor(&self) -> f32 {
        match self.moves.load {
            Load::Light => 1.0,
            l => l.speed(30) as f32 / 30.0,
        }
    }

    /// Whether the hero travels at the fast pace (running): −5 to their passive Perception.
    pub(super) fn hero_fast_pace(&self) -> bool {
        !self.sneaking() && self.player().moving && super::input::act_down(super::input::Act::Run)
    }

    /// The hero's passive Perception: 10 + Perception (±5 for advantage / disadvantage: dim
    /// light, a helper, the travel pace; 0 in darkness).
    pub(super) fn hero_passive_perception(&self) -> i32 {
        self.world.passive("perception").unwrap_or(10) as i32
    }

    /// `who` eats `food` and drinks `water` days' worth (*Eat / drink* on an item it used from its own bag, `eat()`,
    /// `drink()`).
    pub(super) fn nourish(&mut self, who: Who, food: f32, water: f32) {
        if let Some(sheet) = self.sheet_mut(who) {
            sheet.survival.food += food.max(0.0);
            sheet.survival.water += water.max(0.0);
        }
    }

    /// The hero walked for `dt` seconds out of fights: the forced march's hours.
    pub(super) fn march_step(&mut self, dt: f32) {
        let day = self.project.config.day_minutes;
        if !self.project.config.rules.forced_march || day <= 0.0 || self.fight.is_some() || self.hero_jumping() {
            return;
        }
        self.march_hours(dt * 24.0 / (day * 60.0));
    }

    /// `hours` more on the march (walking on a map, a journey's hours on the road), when that rule is on: each one's own
    /// CON saves past eight hours. Who lies at 0 hit points is carried.
    pub(super) fn march_hours(&mut self, hours: f32) {
        if !self.project.config.rules.forced_march || hours <= 0.0 {
            return;
        }
        for who in self.party_here() {
            if self.who_hp(who).0 <= 0 {
                continue;
            }
            let Some(sheet) = self.sheet_mut(who) else { continue };
            sheet.survival.march += hours;
            for dc in sheet.survival.march_saves_due() {
                if !self.who_check(who, "con", dc, true).is_some_and(|r| r.success == Some(true)) {
                    self.ui.toast(self.said_of(who, "The march wears you out.", "The march wears {} out."));
                    self.tire(who, 1);
                }
            }
        }
    }

    /// Once a frame: the end of each day that passed for the hero and each party member here, by its own food and water
    /// (when they count), its own CON save and exhaustion. Nobody hungers at 0 hit points.
    pub(super) fn update_survival(&mut self) {
        let today = self.world.clock.day;
        let on = self.project.config.rules.food_water && !self.on_title();
        for who in self.party_here() {
            let Some(sheet) = self.sheet_mut(who) else { continue };
            let s = &mut sheet.survival;
            let Some(mut day) = s.day.filter(|_| on) else {
                // (A game begins with the hero's day, which is still to be eaten for; a member joins in the middle of one
                // and has had its meals.)
                if on && who != Who::HERO {
                    (s.food, s.water) = (s.food.max(1.0), s.water.max(1.0));
                }
                s.day = Some(today);
                continue;
            };
            if day >= today {
                continue;
            }
            while day < today && self.game_over.is_none() && self.who_hp(who).0 > 0 {
                day += 1;
                let Some(sheet) = self.sheet_mut(who) else { break };
                sheet.survival.day = Some(day);
                let end = sheet.survival.end_day();
                let mut levels = end.exhaustion;
                if end.food_save && !self.who_check(who, "con", 10, true).is_some_and(|r| r.success == Some(true)) {
                    levels += 1;
                }
                if end.hungry {
                    self.ui.toast(self.said_of(who, "You go hungry.", "{} goes hungry."));
                }
                if end.thirsty {
                    self.ui.toast(self.said_of(who, "You are parched.", "{} is parched."));
                }
                if levels > 0 {
                    self.tire(who, levels);
                }
            }
            if let Some(sheet) = self.sheet_mut(who) {
                sheet.survival.day = Some(today.max(day));
            }
        }
    }

    /// Gives `who` `levels` of exhaustion.
    fn tire(&mut self, who: Who, levels: u8) {
        self.give_condition(who, &ConditionSpec { level: levels, ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
    }

    /// `survival=` for status: `food:1.0 water:0.5 unfed:0 march:3.2h` (the parts whose rule is
    /// on), `-` with both off.
    pub(super) fn survival_status(&self) -> String {
        let said = self.survival_said(&self.world.hero.survival);
        if said.is_empty() {
            "-".into()
        } else {
            said
        }
    }

    /// `membersurvival=` for status: each party member's as `survival=` says the hero's (`fen:food:1.00 water:0.50
    /// unfed:0`, a member a comma); `-` without members or with both rules off.
    pub(super) fn member_survival_status(&self) -> String {
        let said: Vec<String> = self
            .members_here()
            .into_iter()
            .map(|(i, k)| (&self.loaded.entities[i], self.survival_said(&self.world.party.members[k].sheet.survival)))
            .filter(|(_, said)| !said.is_empty())
            .map(|(e, said)| format!("{}:{said}", if e.name.is_empty() { &e.def } else { &e.name }))
            .collect();
        if said.is_empty() {
            "-".into()
        } else {
            said.join(",")
        }
    }

    /// Food and water today with the days unfed, the hours marched: the parts whose rule is on.
    fn survival_said(&self, s: &Survival) -> String {
        let r = &self.project.config.rules;
        let mut parts = Vec::new();
        if r.food_water {
            parts.push(format!("food:{:.2} water:{:.2} unfed:{}", s.food, s.water, s.unfed));
        }
        if r.forced_march {
            parts.push(format!("march:{:.1}h", s.march));
        }
        parts.join(" ")
    }

    /// `load=` for status: pounds carried / capacity and the load's word (`42/240`,
    /// `300/240:dragging`).
    pub(super) fn load_status(&self) -> String {
        load_said(self.moves.carried, self.hero_capacity(), self.moves.load)
    }

    /// `loads=` for status: each party member's own load as `load=` says the hero's, `kit:30/150,lin:301/150:dragging`
    /// (the name as scripts address it, a space in it as `_`; `-` without members).
    pub(super) fn member_loads_status(&self) -> String {
        let said: Vec<String> = (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()))
            .map(|i| {
                let e = &self.loaded.entities[i];
                let name = if e.name.is_empty() { &e.def } else { &e.name };
                let (carried, cap, load) = self.member_load(i);
                format!("{}:{}", name.replace(' ', "_"), load_said(carried, cap, load))
            })
            .collect();
        if said.is_empty() {
            "-".into()
        } else {
            said.join(",")
        }
    }
}

/// Pounds carried / capacity and the load's word: `42/240`, `300/240:dragging`.
fn load_said(carried: f32, cap: f32, load: Load) -> String {
    let base = format!("{}/{}", carried.round() as i64, cap as i64);
    match load.word() {
        "" => base,
        word => format!("{base}:{word}"),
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
