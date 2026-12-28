//! Hit points: one place each. The hero's and a party member's stand on its sheet (`CharacterState::hp`, saved with it),
//! everyone else's on its entity (`RtEntity::own_hp`); a member in a shape with hit points of its own (*Change shape*
//! without keeping them) uses the shape's meanwhile, which stand on its entity as any character's. Everything asks and changes them here, by `Who`
//! or by the entity. The most a creature can have is worked out: the hero's each time (`player_max_hp`), an entity's
//! `max_hp` when it is built and when its class, level or contagions change (`refresh_member`).

use super::who::Who;
use super::{Game, RtEntity};
use crate::state::{Companion, WorldState};

/// The record of the party member entity `e` is (None: the hero, a summoned creature, anyone else).
pub(super) fn record<'a>(world: &'a WorldState, e: &RtEntity) -> Option<&'a Companion> {
    e.companion.as_ref()?;
    let n = e.uid.checked_sub(super::companions::COMPANION_UID_BASE)?;
    world.party.members.iter().find(|c| c.number == n)
}

/// Whether `e` is in a shape with hit points of its own (*Change shape* without keeping them).
fn beast_hp(e: &RtEntity) -> bool {
    e.shape.as_ref().is_some_and(|s| !s.keep_hp)
}

/// The hit points entity `e` has (not the hero's: [`Game::who_hp`]); for those who hold only the world state.
pub(super) fn hp_in(world: &WorldState, e: &RtEntity) -> i32 {
    match record(world, e) {
        Some(c) if !beast_hp(e) => c.sheet.hp.map_or(e.max_hp, |hp| hp.min(e.max_hp)),
        _ => e.own_hp,
    }
}

impl Game {
    /// The hit points entity `e` has now.
    pub(super) fn hp_of(&self, e: &RtEntity) -> i32 {
        if e.who().is_hero() {
            return self.hp();
        }
        hp_in(&self.world, e)
    }

    /// `who`'s hit points and the most it can have ((0, 0): not on this map).
    pub(super) fn who_hp(&self, who: Who) -> (i32, i32) {
        // (The hero's most is worked out each time.)
        if who.is_hero() {
            return (self.hp(), self.player_max_hp());
        }
        self.loaded.entities.who(who).map_or((0, 0), |e| (self.hp_of(e), e.max_hp))
    }

    /// `who` has `hp` hit points from now on.
    pub(super) fn set_hp(&mut self, who: Who, hp: i32) {
        let on_sheet = who.is_hero() || self.loaded.entities.who(who).is_some_and(|e| !beast_hp(e) && record(&self.world, e).is_some());
        if on_sheet {
            if let Some(s) = self.sheet_mut(who) {
                s.hp = Some(hp);
            }
        } else if let Some(e) = self.loaded.entities.who_mut(who) {
            e.own_hp = hp;
        }
    }

    /// Entity `i` has `hp` hit points from now on.
    pub(super) fn set_hp_at(&mut self, i: usize, hp: i32) {
        self.set_hp(self.loaded.entities[i].who(), hp);
    }

    /// `who` regains `n` hit points, no more than it can have. (What healing does besides: `combat_heal`, `companion_healed`.)
    pub(super) fn gain_hp(&mut self, who: Who, n: i32) {
        // (Chill Touch, a mummy's curse: none comes back.)
        let n = if n > 0 && self.cant_regain_hp(who) { 0 } else { n };
        let (hp, max) = self.who_hp(who);
        self.set_hp(who, (hp + n).min(max));
    }

    // ------------------------------------------------------------------ hit dice

    /// `who`'s hit dice by their sides, the largest first: (sides, how many: the levels of the classes with that die, SRD
    /// 5.2.1). Without a class: the hero a d10 for each level, a member its stat block's (`2d8+2`: two d8), else a d8 for
    /// each level of its definition.
    pub(super) fn hit_dice_pool(&self, who: Who) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for (hc, l) in self.who_classes(who) {
            let die = self.project.db.class(&hc.class).map_or(crate::progression::HIT_DIE as u32, |c| c.hit_die);
            match v.iter_mut().find(|x| x.0 == die) {
                Some(x) => x.1 += l,
                None => v.push((die, l)),
            }
        }
        if v.is_empty() {
            // (Without a class the hero follows the engine's own numbers; a member is what its definition says.)
            v.push(match self.loaded.entities.who(who).filter(|_| !who.is_hero()) {
                None => (crate::progression::HIT_DIE as u32, self.world.player_level()),
                Some(e) => self.stat_block(e).and_then(|b| stat_block_dice(&b.hit_dice)).unwrap_or((8, self.project.db.character(&e.def).map_or(1, |d| d.level.max(1)))),
            });
        }
        v.sort_by_key(|d| std::cmp::Reverse(d.0));
        v
    }

    /// `who`'s hit dice left by their sides (the largest first): the pool less those spent.
    pub(super) fn hit_dice_left(&self, who: Who) -> Vec<(u32, u32)> {
        let spent = |d: u32| self.sheet(who).and_then(|s| s.hit_dice_spent.get(&d)).copied().unwrap_or(0);
        self.hit_dice_pool(who).into_iter().map(|(d, n)| (d, n.saturating_sub(spent(d)))).collect()
    }

    /// `who`'s hit dice: (left, all).
    pub(super) fn hit_dice_count(&self, who: Who) -> (u32, u32) {
        let sum = |v: Vec<(u32, u32)>| v.iter().map(|d| d.1).sum();
        (sum(self.hit_dice_left(who)), sum(self.hit_dice_pool(who)))
    }

    /// `who`'s hit dice as the sheet and the short rest show them: `2/3 d10`, several dice `d10 1/2, d6 1/1`.
    pub(super) fn hit_dice_shown(&self, who: Who) -> String {
        let dice: Vec<(u32, u32, u32)> = self.hit_dice_pool(who).into_iter().zip(self.hit_dice_left(who)).map(|((d, n), (_, left))| (d, left, n)).collect();
        crate::lang::dice(&match dice[..] {
            [(d, left, n)] => format!("{left}/{n} d{d}"),
            _ => dice.iter().map(|(d, left, n)| format!("d{d} {left}/{n}")).collect::<Vec<_>>().join(", "),
        })
    }

    /// `hit_dice=` for status: the hero's, `3/5` (left / all), several dice also by their sides (`3/5:d10:2/3,d6:1/2`).
    pub(super) fn hit_dice_status(&self) -> String {
        let (left, all) = self.hit_dice_count(Who::HERO);
        let (pool, by_die) = (self.hit_dice_pool(Who::HERO), self.hit_dice_left(Who::HERO));
        if pool.len() < 2 {
            return format!("{left}/{all}");
        }
        format!("{left}/{all}:{}", pool.iter().zip(by_die).map(|((d, n), (_, left))| format!("d{d}:{left}/{n}")).collect::<Vec<_>>().join(","))
    }

    /// Whether `who` can spend a hit die now: one left, hurt, not at 0 hit points, on its own hit points (Wild Shape and
    /// Polymorph keep them; *Change shape* may give the shape its own).
    pub(super) fn can_spend_hit_die(&self, who: Who) -> bool {
        let (hp, max) = self.who_hp(who);
        let beast = self.loaded.entities.who(who).is_some_and(beast_hp);
        let cursed = crate::srd::conditions::curses(self.who_conditions(who)).any(|d| d.no_short_rest);
        hp > 0 && hp < max && !beast && !cursed && !self.cant_regain_hp(who) && self.hit_dice_count(who).0 > 0
    }

    /// `who` spends a hit die (its largest left): the die + its CON modifier (at least 0) hit points, into the roll log
    /// under its name. The hit points it gained (None: it couldn't).
    pub(super) fn spend_hit_die(&mut self, who: Who) -> Option<i32> {
        if !self.can_spend_hit_die(who) {
            return None;
        }
        let die = self.hit_dice_left(who).into_iter().find(|d| d.1 > 0)?.0;
        *self.sheet_mut(who)?.hit_dice_spent.entry(die).or_default() += 1;
        let con = self.who_mod(who, crate::srd::Ability::Con);
        let expr = format!("1d{die}{con:+}");
        let rolled = crate::srd::Expr::parse(&expr).map(|e| e.roll(&crate::srd::dice::NoMods)).ok()?;
        let mut rec = crate::srd::RollRecord::plain(&expr, &rolled);
        rec.label = format!("{}: {} {expr}", self.who_name(who), crate::lang::tr_ui("Hit dice"));
        self.world.log_roll(rec);
        // (A contagion halves it, or lets only magic heal.)
        let gain = self.disease_hit_dice_heal(who, rolled.total.max(0) as i32);
        self.gain_hp(who, gain);
        Some(gain)
    }

    /// What a long rest gives `who` itself (SRD 5.2.1, *Long Rest*): hit points full, temporary hit points gone,
    /// all the hit dice back, one level of exhaustion less (with food and water counting only after eating and drinking
    /// that day); the spell it concentrated on is over. One at
    /// 0 hit points gets none of it (a long rest needs 1 hit point to start). A member
    /// who isn't on this map is rested in its record.
    pub(super) fn long_rest_of(&mut self, who: Who) {
        // (A contagion can keep its exhaustion, or its natural healing away.)
        let (keeps, blocks) = (self.disease_keeps_exhaustion(who), self.disease_blocks_rest_healing(who));
        let (heal, food) = (self.combat.enabled() && !blocks && !self.cant_regain_hp(who), self.project.config.rules.food_water);
        self.end_concentration(who);
        // (Its temporary hit points go, and a shape that lives on them with them.)
        self.end_spell_shape(who);
        if self.sheet(who).is_some_and(|s| s.hp != Some(0)) {
            self.rest_saves(who);
            self.max_hp_rested(who);
        }
        // (The most it can have now: a bite's poison may have taken some of it, a curse kept it away.)
        let max = self.who_hp(who).1;
        let Some(s) = self.sheet_mut(who) else { return };
        // (The march is over.)
        let fed = !food || s.survival.fed();
        s.survival.rested();
        if s.hp == Some(0) {
            return;
        }
        if fed && !keeps {
            crate::srd::conditions::lower_exhaustion(&mut s.effects, 1);
        }
        s.temp_hp = 0;
        s.hit_dice_spent.clear();
        if heal && max > 0 {
            self.set_hp(who, max);
        } else if heal {
            s.hp = None;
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
}
