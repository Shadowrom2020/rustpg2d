//! The survival rules in play (`srd/survival.rs`): the hero's load (always: the carrying capacity), food and water at
//! the end of each day and the forced march (each an option of the *Rules* settings page), the travel pace's checks.

use super::Game;
use crate::srd::survival::{capacity, capacity_sized, Load};
use crate::srd::{Ability, Condition, ConditionSpec, Mode};

impl Game {
    /// Pounds the hero carries: the bag's stacks and what they wear and hold (the purse holds a
    /// value, not coins: it weighs nothing).
    pub(super) fn carried_weight(&self) -> f32 {
        let db = &self.project.db;
        let weigh = |s: &crate::inventory::ItemStack| db.item(&s.item).map_or(0.0, |d| d.weight * s.count as f32);
        self.world.hero.inventory.slots.iter().flatten().map(weigh).sum::<f32>() + self.world.hero.equipment.stacks().map(weigh).sum::<f32>()
    }

    /// The hero's load now (worked out once a frame by [`Game::refresh_load`]).
    pub(super) fn hero_load(&self) -> Load {
        self.moves.load
    }

    /// Once a frame: the load, and the travel pace checks read; each party member's load (its own items against its own
    /// capacity: what one carries never counts for another).
    pub(super) fn refresh_load(&mut self) {
        let weight = self.carried_weight();
        let load = Load::of(weight, self.world.abilities.score(Ability::Str));
        self.moves.carried = weight;
        self.moves.load = load;
        self.world.training.pace = self.hero_pace();
        for i in 0..self.loaded.entities.len() {
            if !self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()) {
                continue;
            }
            let (carried, cap) = (self.member_carried(i), self.member_capacity(i));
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

    /// Pounds party member `i` carries: its bag's stacks and what it wears and holds.
    pub(super) fn member_carried(&self, i: usize) -> f32 {
        let db = &self.project.db;
        let e = &self.loaded.entities[i];
        let weigh = |s: &crate::inventory::ItemStack| db.item(&s.item).map_or(0.0, |d| d.weight * s.count as f32);
        self.bag_of(e).into_iter().chain(self.gear_of(e).stacks()).map(weigh).sum::<f32>()
    }

    /// Party member `i`'s carrying capacity: its own STR and size (its stat block, a member with a class as its levels
    /// raised it; without one the SRD's commoner).
    pub(super) fn member_capacity(&self, i: usize) -> f32 {
        let b = self.who_block(super::turns::Who::Npc(self.loaded.entities[i].uid)).unwrap_or_else(crate::srd::commoner);
        capacity_sized(b.abilities.score(Ability::Str), b.size)
    }

    /// Party member `i`'s pounds carried, its capacity and the load they make, worked out now (the window, `status`,
    /// scripts: the frame's [`Game::refresh_load`] may not have run since its items changed).
    pub(super) fn member_load(&self, i: usize) -> (f32, f32, Load) {
        let (carried, cap) = (self.member_carried(i), self.member_capacity(i));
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
                crate::script::MemberCarry { uid: e.uid, name: e.name.clone(), items, carried, capacity }
            })
            .collect()
    }

    /// The load `who` carries: the hero's, a party member's (its own); anyone else carries nothing that slows it.
    pub(super) fn who_load(&self, who: super::turns::Who) -> Load {
        match who {
            super::turns::Who::Player => self.moves.load,
            super::turns::Who::Npc(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()).map_or(Load::Light, |l| l.load),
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

    /// The hero eats `food` and drinks `water` days' worth (*Eat / drink*, `eat()`, `drink()`; a party member's own use of
    /// an item feeds that member: [`Game::nourish_member`]).
    pub(super) fn nourish(&mut self, food: f32, water: f32) {
        self.world.hero.survival.food += food.max(0.0);
        self.world.hero.survival.water += water.max(0.0);
    }

    /// The hero walked for `dt` seconds out of fights: the forced march's hours.
    pub(super) fn march_step(&mut self, dt: f32) {
        let day = self.project.config.day_minutes;
        if !self.project.config.rules.forced_march || day <= 0.0 || self.fight.is_some() || self.hero_jumping() {
            return;
        }
        self.march_hours(dt * 24.0 / (day * 60.0));
    }

    /// `hours` more on the march (walking on a map, a journey's hours on the road): the forced
    /// march's saves past eight hours, when that rule is on.
    pub(super) fn march_hours(&mut self, hours: f32) {
        if !self.project.config.rules.forced_march || hours <= 0.0 {
            return;
        }
        self.world.hero.survival.march += hours;
        for dc in self.world.hero.survival.march_saves_due() {
            let ok = self.world.check("con", dc, Mode::Normal, true).is_some_and(|r| r.success == Some(true));
            if !ok {
                self.ui.toast(crate::lang::tr_ui("The march wears you out.").into_owned());
                self.add_exhaustion(1);
            }
        }
        // (Each party member marches too, with its own saves, 0.44.)
        self.members_march(hours);
    }

    /// A long rest: the march is over; exhaustion goes down only after some food and water that
    /// day (when they count). Returns whether the rest lowers exhaustion.
    pub(super) fn rest_survival(&mut self) -> bool {
        let fed = self.world.hero.survival.fed();
        self.world.hero.survival.rested();
        !self.project.config.rules.food_water || fed
    }

    /// Once a frame: the end of each day that passed (food and water, when they count).
    pub(super) fn update_survival(&mut self) {
        // (Each party member's own food and water, 0.44: `member_state.rs`.)
        self.update_members_survival();
        let today = self.world.day;
        if !self.project.config.rules.food_water || self.on_title() {
            self.world.hero.survival.day = Some(today);
            return;
        }
        let Some(mut day) = self.world.hero.survival.day else {
            self.world.hero.survival.day = Some(today);
            return;
        };
        while day < today && self.game_over.is_none() {
            day += 1;
            let end = self.world.hero.survival.end_day();
            let mut levels = end.exhaustion;
            if end.food_save && !self.world.check("con", 10, Mode::Normal, true).is_some_and(|r| r.success == Some(true)) {
                levels += 1;
            }
            if end.hungry {
                self.ui.toast(crate::lang::tr_ui("You go hungry.").into_owned());
            }
            if end.thirsty {
                self.ui.toast(crate::lang::tr_ui("You are parched.").into_owned());
            }
            if levels > 0 {
                self.add_exhaustion(levels);
            }
            self.world.hero.survival.day = Some(day);
        }
        self.world.hero.survival.day = Some(today.max(day));
    }

    /// Gives the hero `levels` of exhaustion.
    fn add_exhaustion(&mut self, levels: u8) {
        let mut spec = ConditionSpec::new(Condition::Exhaustion, 0.0);
        spec.level = levels;
        self.apply_player_effect(&spec);
    }

    /// `survival=` for status: `food:1.0 water:0.5 unfed:0 march:3.2h` (the parts whose rule is
    /// on), `-` with both off.
    pub(super) fn survival_status(&self) -> String {
        let r = &self.project.config.rules;
        let s = &self.world.hero.survival;
        let mut parts = Vec::new();
        if r.food_water {
            parts.push(format!("food:{:.2} water:{:.2} unfed:{}", s.food, s.water, s.unfed));
        }
        if r.forced_march {
            parts.push(format!("march:{:.1}h", s.march));
        }
        if parts.is_empty() {
            "-".into()
        } else {
            parts.join(" ")
        }
    }

    /// `load=` for status: pounds carried / capacity and the load's word (`42/240`,
    /// `300/240:dragging`).
    pub(super) fn load_status(&self) -> String {
        let cap = capacity(self.world.abilities.score(Ability::Str));
        load_said(self.moves.carried, cap, self.moves.load)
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
