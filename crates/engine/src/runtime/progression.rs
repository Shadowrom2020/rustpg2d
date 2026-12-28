//! Experience and levels at runtime: XP for defeated characters and completed quests,
//! level-ups (SRD hit points) and the numbers the HUD and the character window
//! show. The settings and the level math are in [`crate::progression`].

use super::who::Who;
use super::Game;
use crate::srd::conditions;

impl Game {
    /// Experience and levels are on for this project.
    pub(super) fn progression_on(&self) -> bool {
        self.project.config.progression.enabled
    }

    /// The player's max HP (SRD): the hit die (a d10 until classes) at level 1 plus the CON
    /// modifier, each level's roll or average plus CON and the race's per-level bonus. 0 = the
    /// game has no combat (the player character is no combatant).
    pub(super) fn player_max_hp(&self) -> i32 {
        if !self.combat.enabled() {
            return 0;
        }
        let race = self.player_race();
        let level = if self.progression_on() { self.world.player_level() } else { 1 };
        // (Wild Shape and Polymorph keep the hero's own hit points, maximum included: their own Constitution, not the beast's.)
        let scores = self.world.hero.shape.as_ref().map_or(&self.world.person.abilities, |s| &s.abilities);
        let con = scores.modifier(crate::srd::Ability::Con);
        let traits = self.hero_traits();
        let per_level = race.as_ref().map_or(0, |r| r.hp_per_level) + traits.as_ref().map_or(0, |t| t.hp_per_level);
        // (Several classes: their features' hit points by their own levels, `hp_extra`.)
        let extra = if self.progression_on() { traits.as_ref().map_or(0, |t| t.hp_extra) } else { 0 };
        // (Plus what the game's creator set above the rules at the start: `HeroOwn::max_hp`.)
        let hp = crate::progression::max_hp_die(self.first_hit_die(Who::HERO), level, con, &self.world.hero.hp_rolls, per_level) + extra + self.world.person.own.max_hp;
        // (A disease can lower it: a diseased rat's bite; at 0 the hero dies.)
        // (SRD 5.2.1: exhaustion no longer lowers it.)
        (hp - self.disease_hp_lost(super::who::Who::HERO)).max(1)
    }

    /// Hit points never stay above the maximum: whatever lowered it (a class or level set by a
    /// script, Constitution, a disease, an item taken off) brings them down to it
    /// the next frame. (Temporary hit points are apart: `CharacterState::temp_hp`.) The scores items
    /// raise are raised first: a script that set a score put them back to the base until
    /// `update_skills`, and a Constitution an amulet gives counts.
    pub(super) fn keep_hp_within_max(&mut self) {
        // (Everyone else's stands on its entity: counted again when what a bite or a drained life took off it changed.)
        let changed: Vec<Who> = self.loaded.entities.iter().filter(|e| e.active && e.max_hp > 0 && conditions::max_hp_lost(self.effects_of(e)) != e.max_hp_lost).map(|e| e.who()).collect();
        for who in changed {
            self.count_max_hp_lost(who);
        }
        let Some(hp) = self.world.hero.hp else { return };
        self.refresh_item_abilities();
        let max = self.player_max_hp();
        if max > 0 && hp > max {
            self.world.hero.hp = Some(max);
        }
    }

    /// The class someone's next level goes to before the level-up window chooses (`who`: a pending
    /// level-up's key): the one its last level went to, else its first class.
    pub(super) fn levelled_class(&self, who: &str) -> String {
        let Some(w) = self.subject_of(who) else { return String::new() };
        let classes = self.who_classes(w);
        let last = self.sheet(w).map_or(String::new(), |s| s.levelled_class.clone());
        classes.iter().find(|(hc, _)| hc.class == last).or(classes.first()).map_or(String::new(), |(hc, _)| hc.class.clone())
    }

    /// A character's SRD stat block: the placed character's own, else its definition's.
    pub(super) fn stat_block<'a>(&'a self, e: &'a super::RtEntity) -> Option<&'a crate::srd::StatBlock> {
        if e.kind != crate::entity::EntityKind::Character {
            return None;
        }
        // (A spirit summoned at a slot: its block as cast, `SummonScale`.)
        if let Some(b) = e.summon.as_ref().and_then(|s| s.block.as_deref()) {
            return Some(b);
        }
        let placed = self.loaded.map.entities.iter().find(|p| p.uid == e.uid).and_then(|p| p.stats.as_ref());
        placed.or_else(|| self.project.db.character(&e.def).and_then(|c| c.stats.as_ref()))
    }

    /// `statblocks=` for `status`: characters within 8 tiles that have a stat block,
    /// `name:template:hp/ac` (the definition id when unnamed, `-` for a hand-made block).
    pub(super) fn statblocks_status(&self) -> Vec<String> {
        let reach = 8.0 * self.ts();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && e.body.pos.distance(self.player().pos) <= reach)
            .filter_map(|e| {
                let name = if e.name.is_empty() { &e.def } else { &e.name };
                // A party member with a class: the block fights use (`class-ranger`).
                if let (Some((hc, _)), Some(b)) = (self.member_class(e.uid), self.member_block(e.uid)) {
                    return Some(format!("{name}:class-{}:{}/{}", hc.class, b.hp, b.ac));
                }
                let s = self.stat_block(e)?;
                Some(format!("{name}:{}:{}/{}", if s.template.is_empty() { "-" } else { &s.template }, s.hp, s.ac))
            })
            .collect()
    }

    /// Adds (negative: removes) experience and raises the level as far as it reaches; every
    /// level gives max HP (healed by as much), with one message each.
    /// Losing experience never lowers the level.
    pub(super) fn give_xp(&mut self, n: i64) {
        if !self.progression_on() || n == 0 {
            return;
        }
        // Script hook: the amount can change.
        let n = if self.hooked("xp") { crate::hooks::int(&self.hook("xp", crate::hooks::map([("amount", n.into())])), "amount", n) } else { n };
        if n == 0 {
            return;
        }
        // Split among the party members who level (the hero and companions with a class here).
        let members = self.levelling_members();
        let n = if n > 0 && !members.is_empty() { n / (members.len() as i64 + 1) } else { n };
        let mut rose = false;
        for uid in members {
            rose |= self.gain_xp(Who::of(uid), n);
        }
        rose |= self.gain_xp(Who::HERO, n);
        if rose {
            self.level_fanfare();
        }
    }

    /// The project's level-up fanfare (a music effect), else the pickup sound.
    fn level_fanfare(&mut self) {
        let fanfare = self.project.config.sfx.level_up.clone();
        if !fanfare.is_empty() && self.project.db.sound(&fanfare).is_some() {
            self.audio.play_music_effect(&fanfare);
        } else {
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// `who`'s share of experience, the hero's or a party member's with a class: the levels it reaches, whose choices wait
    /// for the level-up window. Whether it gained one.
    pub(super) fn gain_xp(&mut self, who: Who, n: i64) -> bool {
        if let Some(uid) = who.npc() {
            // (A member's class, level and experience are its definition's until they first count.)
            let Some((hc, level)) = self.member_class(uid).filter(|(hc, _)| self.project.db.class(&hc.class).is_some()) else { return false };
            let Some(k) = self.member_save_index(uid) else { return false };
            self.member_record(k, &hc, level);
        }
        let p = self.project.config.progression.clone();
        let Some(s) = self.sheet_mut(who) else { return false };
        s.xp = if n > 0 { s.xp.saturating_add(n as u64) } else { s.xp.saturating_sub(n.unsigned_abs()) };
        let xp = s.xp;
        let mut rose = false;
        while self.who_class_level(who) < p.max_level.max(1) && xp >= p.xp_for_level(self.who_class_level(who) + 1) {
            self.level_up(who, p.hit_points);
            rose = true;
        }
        rose
    }

    /// `who` reaches its next level: its class's hit die (an average or a roll), the choices waiting for the level-up
    /// window, the prepared spells it may change.
    fn level_up(&mut self, who: Who, hit_points: crate::progression::HitPoints) {
        let Some(key) = self.levels_key(who) else { return };
        let level = self.who_class_level(who) + 1;
        let (max, first_die) = (self.who_hp(who).1, self.first_hit_die(who));
        // The level goes to the class the last one went to (the level-up window may give it to
        // another: multiclassing); the first class's levels are those the others lack.
        let to = self.levelled_class(&key);
        let class = self.project.db.class(&to).cloned();
        // The hit die for this level (of the class it went to): its average or a roll, into the roll log like every other
        // roll (the SRD).
        let hit_die = class.as_ref().map_or(first_die, |c| c.hit_die as i32);
        let avg = hit_die / 2 + 1;
        let die = match hit_points {
            crate::progression::HitPoints::Average => avg,
            crate::progression::HitPoints::Rolled => self.world.roll_dice(&format!("1d{hit_die}")).map_or(avg, |r| r.total as i32),
        };
        let con = self.who_mod(who, crate::srd::Ability::Con);
        let race = self.race_of(who).map_or(0, |r| r.0.hp_per_level);
        let per_level = race + self.who_traits(who).map_or(0, |t| t.hp_per_level);
        // Script hook: what the level gives can change.
        let mut gain = (die + con).max(1) + per_level;
        if self.hooked("level_up") {
            use crate::hooks::{int, map};
            // (`mana` stays in the map for scripts of 0.29 and older: always 0, spells use slots.)
            let m = self.hook("level_up", map([("who", self.who_key(who).into()), ("level", (level as i64).into()), ("hp", (gain as i64).into()), ("mana", 0i64.into())]));
            gain = int(&m, "hp", gain as i64) as i32;
        }
        let Some(s) = self.sheet_mut(who) else { return };
        s.level = level;
        if let Some(c) = s.more_classes.iter_mut().find(|c| c.class == to) {
            c.level += 1;
        }
        // (Levels before it without a roll count as the first class's averages. A hook's gain: the die part that gives it, so
        // the maximum follows.)
        s.hp_rolls.resize((level as usize - 2).max(s.hp_rolls.len()), first_die / 2 + 1);
        s.hp_rolls.push(gain - per_level - con);
        if self.combat.enabled() {
            self.max_hp_changed(who, max);
        }
        let gained = self.who_hp(who).1 - max;
        let said = self.said_of(who, "Level {}!", "{}: level {}!");
        let more = if gained == 0 { String::new() } else { format!("  {}", crate::lang::tr_ui("{} HP").replacen("{}", &format!("{gained:+}"), 1)) };
        self.ui.toast(format!("{}{more}", said.replacen("{}", &level.to_string(), 1)));
        // A class: the level's choices (and, with another class to take, the class) wait for the
        // level-up window; its features count now.
        let Some(c) = class else { return };
        let class_level = self.who_classes(who).iter().find(|x| x.0.class == to).map_or(level, |x| x.1);
        if self.level_has_choices(&c, class_level) || !c.levels.get(class_level as usize - 1).is_none_or(|l| l.features.is_empty()) || self.class_options(&key).len() > 1 {
            self.world.party.levelups.push(crate::state::PendingLevel { who: key, level, class: to, ..Default::default() });
        }
        if who.is_hero() {
            // Features that raise scores (Primal Champion: STR and CON +4, to 24) do it now: the hero's scores are its own,
            // raised for good; a member's stand in its definition, its features' raises are counted with them (`member_block`).
            for f in c.levels.get(class_level as usize - 1).map(|l| l.features.clone()).unwrap_or_default() {
                for e in c.feature(&f).map(|x| x.effects.clone()).unwrap_or_default() {
                    if let crate::classes::FeatureEffect::AbilityBonus { ability, amount, max } = e {
                        let base = self.world.base_abilities_mut();
                        let v = base.score(ability);
                        base.set(ability, (v + amount).min(max));
                    }
                }
            }
            self.refresh_training();
        }
        // (Bards, sorcerers and warlocks change a prepared spell at a level-up.)
        self.renew_prepare_swaps(who, false);
    }

    /// The hit die of `who`'s first class (a d10 without a class).
    pub(super) fn first_hit_die(&self, who: Who) -> i32 {
        self.who_classes(who).first().and_then(|(hc, _)| self.project.db.class(&hc.class)).map_or(crate::progression::HIT_DIE, |c| c.hit_die as i32)
    }

    /// Whom a pending level-up of `who` names (`PendingLevel::who`): "player", a member's key (`subject_of` reads it back).
    pub(super) fn levels_key(&self, who: Who) -> Option<String> {
        match who.npc() {
            None => Some("player".into()),
            Some(uid) => self.member_key(uid),
        }
    }

    /// Party member `k` of the save (of class `hc` at `level`) gets its own class, level and experience
    /// the first time they count: the experience its level stands at, the hit points of the levels
    /// before as averages.
    pub(super) fn member_record(&mut self, k: usize, hc: &crate::classes::HeroClass, level: u32) {
        let p = self.project.config.progression.clone();
        let die = self.project.db.class(&hc.class).map_or(10, |c| c.hit_die as i32);
        let comp = &mut self.world.party.members[k];
        if comp.sheet.class.is_none() {
            comp.sheet.class = Some(hc.clone());
        }
        if comp.sheet.level == 0 {
            comp.sheet.level = level;
            comp.sheet.xp = comp.sheet.xp.max(p.xp_for_level(level));
            comp.sheet.hp_rolls.resize((level as usize).saturating_sub(1).max(comp.sheet.hp_rolls.len()), die / 2 + 1);
        }
    }

    /// `give_xp(amount, target)` and *Give XP* with a target: experience for one party member alone
    /// (not shared with the hero), who levels up from it as the hero does; its choices wait for the
    /// level-up window. Someone who is no party member here gets nothing (logged).
    pub(super) fn give_member_xp(&mut self, target: &str, owner: Option<u32>, n: i64) {
        if !self.progression_on() || n == 0 {
            return;
        }
        let Some(i) = self.entity_index(target, owner).filter(|&i| self.loaded.entities[i].companion.is_some()) else {
            crate::say!(Script, "give_xp: '{target}' is no party member here; nothing happens");
            return;
        };
        let uid = self.loaded.entities[i].uid;
        if self.member_class(uid).is_none_or(|(hc, _)| self.project.db.class(&hc.class).is_none()) {
            crate::say!(Script, "give_xp: '{target}' has no class to level in; nothing happens");
            return;
        }
        if n > 0 {
            let name = self.display_name(i);
            self.ui.toast(format!("{name} gains {n} XP."));
            if let Some(c) = self.fight.as_mut() {
                c.log(crate::lang::tr_ui("{} gains {} XP.").replacen("{}", &name, 1).replacen("{}", &n.to_string(), 1));
            }
        }
        if self.gain_xp(Who::of(uid), n) {
            self.level_fanfare();
        }
    }

    /// The experience defeating character `i` gives: its stat block's (SRD 5.2.1: the XP of its Challenge Rating) and,
    /// with a class, what that adds to an encounter's difficulty too (`encounter::class_part`).
    pub(super) fn xp_of(&self, i: usize) -> u32 {
        let e = &self.loaded.entities[i];
        self.stat_block(e).map_or(0, |b| b.xp + self.project.db.character(&e.def).map_or(0, crate::srd::encounter::class_part))
    }

    /// Progress inside the current level for the HUD bar: (XP since the level, XP to the next).
    pub(super) fn xp_progress(&self) -> (u64, u64) {
        self.project.config.progression.progress(self.world.player_level(), self.world.hero.xp)
    }

    /// For `status()`.
    pub(super) fn progression_status(&self) -> String {
        format!("xp={} level={}", self.world.hero.xp, self.world.player_level())
    }
}
