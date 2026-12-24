//! Experience and levels at runtime: XP for defeated characters and completed quests,
//! level-ups (SRD hit points) and the numbers the HUD and the character window
//! show. The settings and the level math are in [`crate::progression`].

use super::Game;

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
        // (A beast's shape with hit points of its own, Polymorph's: its hit points.)
        if let Some(s) = self.world.hero.shape.as_ref().filter(|s| !s.own_hp) {
            return s.max_hp;
        }
        let race = self.player_race();
        let level = if self.progression_on() { self.world.player_level() } else { 1 };
        // (Wild Shape keeps the druid's own hit points, maximum included: their own Constitution,
        // not the beast's.)
        let scores = self.world.hero.shape.as_ref().map_or(&self.world.abilities, |s| &s.abilities);
        let con = scores.modifier(crate::srd::Ability::Con);
        let traits = self.hero_traits();
        let per_level = race.as_ref().map_or(0, |r| r.hp_per_level) + traits.as_ref().map_or(0, |t| t.hp_per_level);
        // (Several classes: their features' hit points by their own levels, `hp_extra`.)
        let extra = if self.progression_on() { traits.as_ref().map_or(0, |t| t.hp_extra) } else { 0 };
        // (Plus what the game's creator set above the rules at the start: `HeroOwn::max_hp`.)
        let hp = crate::progression::max_hp_die(self.hit_die(), level, con, &self.world.hero.hp_rolls, per_level) + extra + self.world.hero_own.max_hp;
        // (A disease can lower it: a diseased rat's bite; at 0 the hero dies.)
        // (SRD 5.2.1: exhaustion no longer lowers it.)
        (hp - self.disease_hp_lost(super::turns::Who::Player)).max(1)
    }

    /// Hit points never stay above the maximum: whatever lowered it (a class or level set by a
    /// script, Constitution, a disease, an item taken off) brings them down to it
    /// the next frame. (Temporary hit points are apart: `CharacterState::temp_hp`.) The scores items
    /// raise are raised first: a script that set a score put them back to the base until
    /// `update_skills`, and a Constitution an amulet gives counts.
    pub(super) fn keep_hp_within_max(&mut self) {
        let Some(hp) = self.world.player_hp else { return };
        self.refresh_item_abilities();
        let max = self.player_max_hp();
        if max > 0 && hp > max {
            self.world.player_hp = Some(max);
        }
    }

    /// The class someone's next level goes to before the level-up window chooses (`who`: a pending
    /// level-up's key): the one its last level went to, else its first class.
    pub(super) fn levelled_class(&self, who: &str) -> String {
        let Some(w) = self.subject_of(who) else { return String::new() };
        let classes = self.who_classes(w);
        let last = match w {
            super::turns::Who::Player => self.world.hero.levelled_class.clone(),
            super::turns::Who::Npc(uid) => self.member_save_index(uid).map_or(String::new(), |k| self.world.companions[k].sheet.levelled_class.clone()),
        };
        classes.iter().find(|(hc, _)| hc.class == last).or(classes.first()).map_or(String::new(), |(hc, _)| hc.class.clone())
    }

    /// Hit dice the hero has left (rests spend and regain them).
    pub(super) fn hit_dice_left(&self) -> u32 {
        let level = self.world.player_level();
        self.world.hit_dice.unwrap_or(level).min(level)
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
        for uid in members {
            self.member_xp(uid, n);
        }
        self.world.hero.xp = if n > 0 { self.world.hero.xp.saturating_add(n as u64) } else { self.world.hero.xp.saturating_sub(n.unsigned_abs()) };
        let p = self.project.config.progression.clone();
        while self.world.player_level() < p.max_level.max(1) && self.world.hero.xp >= p.xp_for_level(self.world.player_level() + 1) {
            self.level_up(&p);
        }
    }

    fn level_up(&mut self, p: &crate::progression::Progression) {
        let before = self.world.player_level();
        // (Missing rolls of an older save count as the first class's averages.)
        let first_avg = self.hit_die() / 2 + 1;
        // The level goes to the class the last one went to (the level-up window may give it to
        // another: multiclassing); the first class's levels are those the others lack.
        let to = self.levelled_class("player");
        if let Some(k) = self.world.hero.more_classes.iter().position(|c| c.class == to) {
            self.world.hero.more_classes[k].level += 1;
        }
        self.world.hero.level = before + 1;
        // The hit die for this level (of the class it went to): its average or a roll (the SRD);
        // the levels before that a save of an older version has no roll for count as averages.
        let hit_die = self.project.db.class(&to).map_or(self.hit_die(), |c| c.hit_die as i32);
        let avg = hit_die / 2 + 1;
        while self.world.hero.hp_rolls.len() + 1 < before as usize {
            self.world.hero.hp_rolls.push(first_avg);
        }
        let die = match p.hit_points {
            crate::progression::HitPoints::Average => avg,
            // (Into the roll log, like every other roll.)
            crate::progression::HitPoints::Rolled => self.world.roll_dice(&format!("1d{hit_die}")).map_or(avg, |r| r.total as i32),
        };
        let con = self.world.abilities.modifier(crate::srd::Ability::Con);
        let per_level = self.player_race().map_or(0, |r| r.hp_per_level) + self.hero_traits().map_or(0, |t| t.hp_per_level);
        // Script hook: what the level gives can change.
        let mut hp_gain = (die + con).max(1) + per_level;
        if self.hooked("level_up") {
            use crate::hooks::{int, map};
            let level = self.world.hero.level as i64;
            // (`mana` stays in the map for scripts of 0.29 and older: always 0, spells use slots.)
            let m = self.hook("level_up", map([("level", level.into()), ("hp", (hp_gain as i64).into()), ("mana", 0i64.into())]));
            hp_gain = int(&m, "hp", hp_gain as i64) as i32;
        }
        // (A hook's gain: the die part that gives it, so the max HP follows.)
        self.world.hero.hp_rolls.push(hp_gain - per_level - con);
        if let Some(n) = &mut self.world.hit_dice {
            *n += 1;
        }
        let mut gains = Vec::new();
        if self.combat.enabled() && hp_gain != 0 {
            let max = self.player_max_hp();
            let hp = self.world.player_hp.unwrap_or(max);
            self.world.player_hp = Some((hp + hp_gain).clamp(1, max));
            gains.push(format!("{:+} HP", hp_gain));
        }
        let msg = if gains.is_empty() { format!("Level {}!", self.world.hero.level) } else { format!("Level {}!  {}", self.world.hero.level, gains.join(", ")) };
        self.ui.toast(msg);
        // A class: the level's choices (and, with another class to take, the class) wait for the
        // level-up window; its features count now.
        if let Some(c) = self.project.db.class(&to).cloned() {
            let level = self.world.class_level(&to);
            if self.level_has_choices(&c, level) || !c.levels.get(level as usize - 1).is_none_or(|l| l.features.is_empty()) || self.class_options("player").len() > 1 {
                self.world.levelups.push(crate::state::PendingLevel { who: "player".into(), level: self.world.hero.level, class: to.clone(), ..Default::default() });
            }
            // Features that raise scores (Primal Champion: STR and CON +4, to 24) do it now.
            for f in c.levels.get(level as usize - 1).map(|l| l.features.clone()).unwrap_or_default() {
                for e in c.feature(&f).map(|x| x.effects.clone()).unwrap_or_default() {
                    if let crate::classes::FeatureEffect::AbilityBonus { ability, amount, max } = e {
                        let base = self.world.base_abilities_mut();
                        let v = base.score(ability);
                        base.set(ability, (v + amount).min(max));
                    }
                }
            }
            self.refresh_training();
            // (Bards, sorcerers and warlocks change a prepared spell at a level-up.)
            self.renew_prepare_swaps(false);
        }
        // The project's level-up fanfare (a music effect), else the pickup sound.
        let fanfare = self.project.config.sfx.level_up.clone();
        if !fanfare.is_empty() && self.project.db.sound(&fanfare).is_some() {
            self.audio.play_music_effect(&fanfare);
        } else {
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// A party member's share of experience: its own level-ups (HP by its class's hit die), whose
    /// choices wait for the level-up window like the hero's.
    pub(super) fn member_xp(&mut self, uid: u32, n: i64) {
        let Some((hc, level)) = self.member_class(uid) else { return };
        if self.project.db.class(&hc.class).is_none() {
            return;
        }
        let key = self.member_key(uid).unwrap_or_default();
        let Some(link) = self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()).map(|l| (l.map.clone(), l.uid)) else { return };
        let p = self.project.config.progression.clone();
        let Some(k) = self.world.companions.iter().position(|x| x.map == link.0 && x.uid == link.1) else { return };
        self.member_record(k, &hc, level);
        let comp = &mut self.world.companions[k];
        comp.sheet.xp = if n > 0 { comp.sheet.xp.saturating_add(n as u64) } else { comp.sheet.xp.saturating_sub(n.unsigned_abs()) };
        let name = self.entity_display_name(uid).unwrap_or_default();
        loop {
            let comp = &self.world.companions[k];
            if comp.sheet.level >= p.max_level.max(1) || comp.sheet.xp < p.xp_for_level(comp.sheet.level + 1) {
                break;
            }
            // (The class its last level went to, as the hero's.)
            let to = self.levelled_class(&key);
            let Some(c) = self.project.db.class(&to).cloned() else { break };
            let comp = &mut self.world.companions[k];
            comp.sheet.level += 1;
            if let Some(x) = comp.sheet.more_classes.iter_mut().find(|x| x.class == to) {
                x.level += 1;
            }
            let level = comp.sheet.level;
            let roll = match p.hit_points {
                crate::progression::HitPoints::Average => c.hit_die as i32 / 2 + 1,
                crate::progression::HitPoints::Rolled => crate::srd::dice::die(c.hit_die) as i32,
            };
            comp.sheet.hp_rolls.push(roll);
            let class_level = self.member_classes(uid).iter().find(|x| x.0.class == to).map_or(level, |x| x.1);
            if self.level_has_choices(&c, class_level) || self.class_options(&key).len() > 1 {
                self.world.levelups.push(crate::state::PendingLevel { who: format!("{}:{}", link.0, link.1), level, class: to, ..Default::default() });
            }
            self.ui.toast(format!("{name}: level {level}!"));
        }
        self.refresh_member(uid);
    }

    /// Party member `k` of the save (of class `hc` at `level`) gets its own class, level and experience
    /// the first time they count: the experience its level stands at, the hit points of the levels
    /// before as averages.
    pub(super) fn member_record(&mut self, k: usize, hc: &crate::classes::HeroClass, level: u32) {
        let p = self.project.config.progression.clone();
        let die = self.project.db.class(&hc.class).map_or(10, |c| c.hit_die as i32);
        let comp = &mut self.world.companions[k];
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
            eprintln!("[script] give_xp: '{target}' is no party member here; nothing happens");
            return;
        };
        let uid = self.loaded.entities[i].uid;
        if self.member_class(uid).is_none_or(|(hc, _)| self.project.db.class(&hc.class).is_none()) {
            eprintln!("[script] give_xp: '{target}' has no class to level in; nothing happens");
            return;
        }
        if n > 0 {
            let name = self.display_name(i);
            self.ui.toast(format!("{name} gains {n} XP."));
            if let Some(c) = self.fight.as_mut() {
                c.log(crate::lang::tr_ui("{} gains {} XP.").replacen("{}", &name, 1).replacen("{}", &n.to_string(), 1));
            }
        }
        self.member_xp(uid, n);
    }

    /// The experience defeating character `i` gives: its stat block's (SRD 5.2.1: the XP of its Challenge Rating).
    pub(super) fn xp_of(&self, i: usize) -> u32 {
        self.stat_block(&self.loaded.entities[i]).map_or(0, |b| b.xp)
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
