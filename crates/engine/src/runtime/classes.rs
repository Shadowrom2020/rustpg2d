//! Classes at runtime: the hero's (`CharacterState::class`) and party members' (their definition's,
//! then the same field of their record, with their own level): the hit die, the class's proficiencies, the
//! passive features ([`ClassTraits`]) the numbers read (armor class, speed, attacks, critical
//! hits, fighting styles, resistances…) with the feats taken (`feats.rs`), what checks get from
//! them (`Training`), and the XP split among those who level. The level-up window is `levelup.rs`.

use crate::classes::{ClassDef, ClassTraits, FeatureChoice, FightingStyle, HeroClass};
use crate::srd::Ability;

use super::turns::Who;
use super::Game;

/// A race's spell action cast with the race's spellcasting ability (`casting`) when it names none.
fn with_casting(e: &crate::classes::FeatureEffect, casting: Option<Ability>) -> crate::classes::FeatureEffect {
    use crate::classes::{ActEffect, FeatureEffect};
    match e {
        FeatureEffect::Act { id, name, cost, resource, effect: ActEffect::Spell { spell, level, ability: None }, anim, spend } if casting.is_some() => {
            FeatureEffect::Act { id: id.clone(), name: name.clone(), cost: *cost, resource: resource.clone(), effect: ActEffect::Spell { spell: spell.clone(), level: *level, ability: casting }, anim: anim.clone(), spend: *spend }
        }
        other => other.clone(),
    }
}

/// The choices a race asks for (choice id -> the options picked), as `WorldState::choices` holds the hero's.
pub(in crate::runtime) type RaceChoices = std::collections::BTreeMap<String, Vec<String>>;

impl Game {
    /// The hero's class definition.
    pub(super) fn hero_class(&self) -> Option<&ClassDef> {
        self.project.db.class(&self.world.hero.class.as_ref()?.class)
    }

    /// A combatant's classes with their levels, the first class first (the hero's; a party
    /// member's); empty without a class.
    pub(super) fn who_classes(&self, who: Who) -> Vec<(HeroClass, u32)> {
        match who {
            Who::Player => self.world.class_levels().into_iter().map(|(h, l)| (h.clone(), l)).collect(),
            Who::Npc(uid) => self.member_classes(uid),
        }
    }

    /// A party member's classes with their levels: its class (the levels the later ones don't
    /// have) and those it took later.
    pub(super) fn member_classes(&self, uid: u32) -> Vec<(HeroClass, u32)> {
        let Some((hc, level)) = self.member_class(uid) else { return Vec::new() };
        let more = self.member_save_index(uid).map(|k| self.world.companions[k].sheet.more_classes.clone()).unwrap_or_default();
        let later: u32 = more.iter().map(|c| c.level).sum();
        let mut v = vec![(hc, level.saturating_sub(later).max(1))];
        v.extend(more.into_iter().map(|c| {
            let l = c.level.max(1);
            (c, l)
        }));
        v
    }

    /// The passive features of these classes at their levels (several: by the multiclassing rules).
    fn traits_of(&self, classes: &[(HeroClass, u32)]) -> Option<ClassTraits> {
        let list: Vec<(&ClassDef, u32, &HeroClass)> = classes.iter().filter_map(|(hc, l)| Some((self.project.db.class(&hc.class)?, *l, hc))).collect();
        (!list.is_empty()).then(|| ClassTraits::of_classes(&list))
    }

    /// A class number of a combatant (`rage_damage_bonus`, `sneak_attack.dice_count`,
    /// `martial_arts.dice_value`): the class's that has it, at that class's level (0 = none).
    pub(super) fn who_number(&self, who: Who, name: &str) -> i64 {
        self.who_classes(who).iter().filter_map(|(hc, l)| self.project.db.class(&hc.class).map(|c| c.number(*l, name))).max().unwrap_or(0)
    }

    /// The hero's class features at their level (passive effects added up).
    /// With the worn magic items' effects (also for a hero without a class).
    pub(super) fn hero_traits(&self) -> Option<ClassTraits> {
        let mut class = self.traits_of(&self.who_classes(Who::Player));
        // (The feats taken: also a hero without a class may have been given one.)
        let feats = self.world.taken_feats();
        if !feats.is_empty() {
            let t = class.get_or_insert_with(|| ClassTraits { level: self.world.player_level(), ..ClassTraits::plain() });
            crate::feats::add_traits(t, &self.project.db, &feats, self.hero_class());
        }
        let t = self.with_items(Who::Player, class, self.world.player_level());
        // (The race's traits that act: Lucky, Brave, Breath Weapon…; a lineage's only with it
        // chosen, its spells from their level, cast with the race's spellcasting choice.)
        let level = self.world.player_level();
        let race: Vec<(String, Vec<crate::classes::FeatureEffect>)> = self
            .project
            .db
            .race_full(&self.world.player_race)
            .map(|r| {
                let casting = r.casting_ability(&self.world.choices);
                r.active_traits(&self.world.choices, level).filter(|x| !x.effects.is_empty()).map(|x| (x.id.clone(), x.effects.iter().map(|e| with_casting(e, casting)).collect())).collect()
            })
            .unwrap_or_default();
        if race.is_empty() {
            return t;
        }
        let mut t = t.unwrap_or_else(|| ClassTraits { level, ..ClassTraits::plain() });
        for (id, fx) in race {
            t.add_effects(&fx, self.hero_class(), &id);
        }
        Some(t)
    }

    /// The hero's class feature ids at their levels (chosen options included; every class's).
    pub(super) fn hero_features(&self) -> Vec<String> {
        self.who_classes(Who::Player).iter().filter_map(|(hc, l)| Some(self.project.db.class(&hc.class)?.feature_ids(*l, &hc.subclass, &hc.picks))).flatten().collect()
    }

    /// Whether a combatant has advantage against the creature it grapples (the Grappler feat).
    pub(super) fn has_grapple_advantage(&self, who: Who) -> bool {
        self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::GrappleAdvantage))
    }

    /// The feats a combatant has taken (the hero's: also those given; a party member's: its
    /// class choices').
    pub(super) fn who_feats(&self, who: Who) -> Vec<crate::feats::TakenFeat> {
        match who {
            Who::Player => self.world.taken_feats(),
            Who::Npc(uid) => self.member_class(uid).map(|(hc, _)| crate::feats::in_picks(&hc.picks)).unwrap_or_default(),
        }
    }

    /// The hero's hit die (its first class's; a d10 without a class).
    pub(super) fn hit_die(&self) -> i32 {
        self.hero_class().map_or(crate::progression::HIT_DIE, |c| c.hit_die as i32)
    }

    /// The hero's hit dice by their sides, the largest first: (sides, how many: the levels of the
    /// classes with that die, SRD 5.2.1), one entry for a hero of one class.
    pub(super) fn hit_dice_pool(&self) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for (hc, l) in self.who_classes(Who::Player) {
            let die = self.project.db.class(&hc.class).map_or(crate::progression::HIT_DIE as u32, |c| c.hit_die);
            match v.iter_mut().find(|x| x.0 == die) {
                Some(x) => x.1 += l,
                None => v.push((die, l)),
            }
        }
        if v.is_empty() {
            v.push((crate::progression::HIT_DIE as u32, self.world.player_level()));
        }
        v.sort_by_key(|d| std::cmp::Reverse(d.0));
        v
    }

    /// The hit dice left by their sides (the largest first): the pool less those spent.
    pub(super) fn hit_dice_left_by_die(&self) -> Vec<(u32, u32)> {
        let pool = self.hit_dice_pool();
        if pool.len() == 1 {
            return vec![(pool[0].0, self.hit_dice_left())];
        }
        pool.into_iter().map(|(d, n)| (d, n.saturating_sub(self.world.hero.hit_dice_spent.get(&d).copied().unwrap_or(0)))).collect()
    }

    /// The hero's hit dice as the sheet shows them: `3/5 d10`, several dice `d10 2/3, d6 1/2`.
    pub(super) fn hit_dice_shown(&self, level: u32) -> String {
        let pool = self.hit_dice_pool();
        if pool.len() < 2 {
            return crate::lang::dice(&format!("{}/{} d{}", self.hit_dice_left(), level, self.hit_die()));
        }
        let left = self.hit_dice_left_by_die();
        crate::lang::dice(&pool.iter().map(|(d, n)| format!("d{d} {}/{n}", left.iter().find(|x| x.0 == *d).map_or(0, |x| x.1))).collect::<Vec<_>>().join(", "))
    }

    /// `hit_dice=` for status: `3/5` (left / all), several dice also by their sides
    /// (`3/5:d10:2/3,d6:1/2`).
    pub(super) fn hit_dice_status(&self) -> String {
        let all = format!("{}/{}", self.hit_dice_left(), self.world.player_level());
        let pool = self.hit_dice_pool();
        if pool.len() < 2 {
            return all;
        }
        let left = self.hit_dice_left_by_die();
        format!("{all}:{}", pool.iter().map(|(d, n)| format!("d{d}:{}/{n}", left.iter().find(|x| x.0 == *d).map_or(0, |x| x.1))).collect::<Vec<_>>().join(","))
    }

    /// The classes someone may give its next level (the level-up window's *Class*, `who` a pending
    /// level-up's key): its own, and with multiclassing on every other class whose prerequisites
    /// it meets when it meets those of its own (SRD 5.2.1: 13 in their primary abilities).
    pub(super) fn class_options(&self, who: &str) -> Vec<String> {
        let Some(w) = self.subject_of(who) else { return Vec::new() };
        let own: Vec<String> = self.who_classes(w).into_iter().map(|(hc, _)| hc.class).collect();
        if own.is_empty() || !self.project.config.rules.multiclassing {
            return own;
        }
        let abilities = match w {
            Who::Player => self.world.abilities,
            Who::Npc(uid) => self.member_block(uid).map(|b| b.abilities).unwrap_or_default(),
        };
        let ok = |id: &str| self.project.db.class(id).is_some_and(|c| c.multiclass_ok(&abilities));
        if !own.iter().all(|id| ok(id)) {
            return own;
        }
        let mut v = own.clone();
        v.extend(self.project.db.classes.iter().filter(|c| !own.contains(&c.id) && c.multiclass_ok(&abilities)).map(|c| c.id.clone()));
        v
    }

    /// The combatant a pending level-up's key stands for (`player`, a member's `map:uid`).
    pub(super) fn subject_of(&self, who: &str) -> Option<Who> {
        if who == "player" {
            Some(Who::Player)
        } else {
            self.member_uid(who).map(Who::Npc)
        }
    }

    /// A combatant's class features: the hero's, a party member's.
    pub(super) fn who_traits(&self, who: Who) -> Option<ClassTraits> {
        match who {
            Who::Player => self.hero_traits(),
            Who::Npc(uid) => {
                let classes = self.member_classes(uid);
                let level = self.member_class(uid).map_or(1, |m| m.1);
                let class = self.traits_of(&classes).map(|mut t| {
                    let c = classes.first().and_then(|(hc, _)| self.project.db.class(&hc.class));
                    let feats: Vec<crate::feats::TakenFeat> = classes.iter().flat_map(|(hc, _)| crate::feats::in_picks(&hc.picks)).collect();
                    crate::feats::add_traits(&mut t, &self.project.db, &feats, c);
                    t
                });
                // (Items only for party members.)
                if !self.loaded.entities.iter().any(|e| e.uid == uid && e.companion.is_some()) {
                    return class;
                }
                let t = self.with_items(who, class, level);
                // (Its race's traits that act, as the hero's: its definition's race, the choices among its classes'.)
                let Some((race, choices)) = self.member_race(uid) else { return t };
                let casting = race.casting_ability(&choices);
                let fx: Vec<(String, Vec<crate::classes::FeatureEffect>)> = race.active_traits(&choices, level).filter(|x| !x.effects.is_empty()).map(|x| (x.id.clone(), x.effects.iter().map(|e| with_casting(e, casting)).collect())).collect();
                if fx.is_empty() {
                    return t;
                }
                let c = classes.first().and_then(|(hc, _)| self.project.db.class(&hc.class));
                let mut t = t.unwrap_or_else(|| ClassTraits { level, ..ClassTraits::plain() });
                for (id, fx) in fx {
                    t.add_effects(&fx, c, &id);
                }
                Some(t)
            }
        }
    }

    /// A party member's race: its definition's, merged with its parent race, and the race's choices it made (found
    /// among its classes' choices: a dragonborn's ancestry). None for anyone not in the party or without a race.
    pub(in crate::runtime) fn member_race(&self, uid: u32) -> Option<(std::rc::Rc<crate::races::RaceDef>, RaceChoices)> {
        let e = self.loaded.entities.iter().find(|e| e.uid == uid)?;
        e.companion.as_ref()?;
        let race = self.project.db.character(&e.def).map(|d| d.race.as_str()).filter(|r| !r.is_empty())?;
        let r = self.member_races.borrow_mut().entry(race.to_string()).or_insert_with(|| self.project.db.race_full(race).map(std::rc::Rc::new)).clone()?;
        let mut choices = std::collections::BTreeMap::new();
        for (hc, _) in self.member_classes(uid) {
            for (k, v) in hc.picks {
                choices.entry(k).or_insert(v);
            }
        }
        Some((r, choices))
    }

    /// A party member's key in pending level-ups: its home map and uid (`village:130`; its
    /// runtime uid changes from map to map).
    pub(super) fn member_key(&self, uid: u32) -> Option<String> {
        let l = self.loaded.entities.iter().find(|e| e.uid == uid)?.companion.as_ref()?;
        Some(format!("{}:{}", l.map, l.uid))
    }

    /// The runtime uid of the party member with that key, when it is on this map.
    pub(super) fn member_uid(&self, key: &str) -> Option<u32> {
        let (map, uid) = key.rsplit_once(':')?;
        let uid: u32 = uid.parse().ok()?;
        self.loaded.entities.iter().find(|e| e.companion.as_ref().is_some_and(|l| l.map == map && l.uid == uid)).map(|e| e.uid)
    }

    /// A party member's class and level: the saved one, else its definition's.
    pub(super) fn member_class(&self, uid: u32) -> Option<(HeroClass, u32)> {
        let e = self.loaded.entities.iter().find(|e| e.uid == uid)?;
        let link = e.companion.as_ref()?;
        let saved = self.world.companions.iter().find(|c| c.uid == link.uid && c.map == link.map);
        let def = self.project.db.character(&e.def);
        let hc = saved.and_then(|c| c.sheet.class.clone()).or_else(|| def.and_then(|d| d.class.clone()))?;
        let level = saved.map(|c| c.sheet.level).filter(|l| *l > 0).or_else(|| def.map(|d| d.level.max(1))).unwrap_or(1);
        Some((hc, level))
    }

    /// Gives the hero a class (the creator, *Set class*): its saving throws and armor, weapon and
    /// tool proficiencies; the level's choices wait for the level-up window.
    pub(super) fn set_hero_class(&mut self, class: &str) {
        let Some(c) = self.project.db.class(class).cloned() else {
            eprintln!("[classes] no class '{class}'");
            return;
        };
        self.world.hero.class = Some(HeroClass { class: class.into(), ..Default::default() });
        // (One class: those taken later go.)
        self.world.hero.more_classes.clear();
        self.world.hero.levelled_class.clear();
        self.world.hero.hit_dice_spent.clear();
        // (A new class: its first prepared spells are chosen freely.)
        self.world.prepare_swaps = crate::classes::ANY_SWAPS;
        // The choices of the levels it has now (level 1's fighting style, expertise, a cleric's domain).
        for level in 1..=self.world.player_level() {
            if self.level_has_choices(&c, level) {
                self.world.levelups.push(crate::state::PendingLevel { who: "player".into(), level, ..Default::default() });
            }
        }
        self.refresh_training();
    }

    /// *Set class* / `set_class`: the hero's (`target` "player") or a party member's class; `level`
    /// 0 keeps the level (a party member's is set when above 0).
    pub(super) fn set_class_of(&mut self, target: &str, class: &str, level: u32, owner: Option<u32>) {
        if target.eq_ignore_ascii_case("player") {
            self.set_hero_class(class);
            return;
        }
        let Some(c) = self.project.db.class(class).cloned() else {
            eprintln!("[classes] no class '{class}'");
            return;
        };
        let Some(i) = self.entity_index(target, owner) else {
            eprintln!("[classes] Set class: no character '{target}' on this map");
            return;
        };
        let e = &self.loaded.entities[i];
        let (uid, def_level) = (e.uid, self.project.db.character(&e.def).map_or(1, |d| d.level.max(1)));
        let Some(link) = e.companion.clone() else {
            eprintln!("[classes] Set class: '{target}' is not a party member");
            return;
        };
        let Some(m) = self.world.companions.iter_mut().find(|m| m.uid == link.uid && m.map == link.map) else { return };
        m.sheet.class = Some(HeroClass { class: class.into(), ..Default::default() });
        m.sheet.more_classes.clear();
        if level > 0 {
            m.sheet.level = level;
        }
        // Experience and hit point rolls to match the level (averages for the levels it skipped).
        if m.sheet.level > 0 {
            m.sheet.xp = m.sheet.xp.max(self.project.config.progression.xp_for_level(m.sheet.level));
            m.sheet.hp_rolls.resize((m.sheet.level as usize).saturating_sub(1).max(m.sheet.hp_rolls.len()), c.hit_die as i32 / 2 + 1);
        }
        let at = if m.sheet.level > 0 { m.sheet.level } else { def_level };
        let key = format!("{}:{}", link.map, link.uid);
        for l in 1..=at {
            if self.level_has_choices(&c, l) {
                self.world.levelups.push(crate::state::PendingLevel { who: key.clone(), level: l, ..Default::default() });
            }
        }
        self.refresh_member(uid);
    }

    /// Whether reaching `level` of class `c` asks for choices (subclass, ability scores,
    /// expertise, a fighting style, skills).
    pub(super) fn level_has_choices(&self, c: &ClassDef, level: u32) -> bool {
        level == c.subclass_level || c.levels.get(level as usize - 1).is_some_and(|l| l.features.iter().any(|f| c.feature(f).is_some_and(|f| f.choice.is_some()))) || Self::spell_gains(c, level) != (0, 0)
    }

    /// The hero's items' bonuses to the checks of a skill or tool (`FeatureEffect::CheckBonus`): skill, bonus, the
    /// item's name (said in the roll line).
    fn check_bonus_items(&self) -> Vec<(String, i32, String)> {
        self.magic_in_effect(Who::Player)
            .into_iter()
            .flat_map(|d| {
                let name = crate::lang::tr(&d.name);
                d.magic.iter().flat_map(|m| m.effects.iter()).filter_map(move |e| if let crate::classes::FeatureEffect::CheckBonus { skill, bonus } = e { Some((crate::srd::abilities::proficiency_id(skill), *bonus, name.clone())) } else { None })
            })
            .collect()
    }

    /// What the hero's class adds to checks (after every change of class, level or choice, and
    /// after loading).
    pub(super) fn refresh_training(&mut self) {
        let Some(t) = self.hero_traits() else {
            self.world.training = Default::default();
            return;
        };
        // The class's saving throws and proficiencies (also for a save that was given its class
        // by hand), then those its features add.
        if let Some(c) = self.hero_class() {
            let base: Vec<String> = c.saves.iter().map(|s| format!("save:{s}")).chain(c.proficiencies.iter().cloned()).collect();
            for p in base {
                self.world.set_proficient(&p, true);
            }
        }
        // (A class taken later: only what it gives a multiclass character.)
        let later: Vec<String> = self.world.hero.more_classes.iter().filter_map(|hc| self.project.db.class(&hc.class)).flat_map(|c| c.multiclass_proficiencies.clone()).collect();
        for p in later {
            self.world.set_proficient(&p, true);
        }
        for p in &t.proficiencies {
            self.world.set_proficient(p, true);
        }
        self.world.training = crate::srd::check::Training {
            expertise: t.expertise.iter().map(|e| crate::srd::abilities::proficiency_id(e)).collect(),
            half: t.half_prof.clone(),
            half_all: t.all_half,
            reliable: t.reliable,
            save_advantage: t.save_advantage.clone(),
            check_advantage: t.check_advantage.iter().map(|e| crate::srd::abilities::proficiency_id(e)).collect(),
            save_bonus: t.bonus(crate::classes::BonusTo::Saves),
            check_bonus: self.check_bonus_items(),
            lucky: t.riders.iter().any(|e| matches!(e, crate::classes::FeatureEffect::Lucky)),
            ..Default::default()
        };
    }

    /// The hero's armor class with the class: an unarmored formula when no body armor is worn
    /// (the best of them), the Defense style's +1 in armor.
    pub(super) fn class_armor_class(&self, worn: i32, body_armor: bool, shield: i32) -> i32 {
        let Some(t) = self.hero_traits() else { return worn };
        let a = &self.world.abilities;
        let mut ac = worn;
        if !body_armor {
            for (base, abilities, shield_ok) in &t.armor {
                if !shield_ok && shield > 0 {
                    continue;
                }
                ac = ac.max(base + abilities.iter().map(|x| a.modifier(*x)).sum::<i32>() + shield);
            }
        } else if t.styles.contains(&FightingStyle::Defense) {
            ac += 1;
        }
        ac
    }

    /// Feet the class adds to the hero's speed (`unarmored`: without armor and shield).
    pub(super) fn class_speed_ft(&self, unarmored: bool) -> u32 {
        self.hero_traits().map_or(0, |t| t.speed_ft + if unarmored { t.speed_unarmored_ft } else { 0 })
    }

    /// The party members on this map that level (they have a class).
    pub(super) fn levelling_members(&self) -> Vec<u32> {
        self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some() && self.member_class(e.uid).is_some()).map(|e| e.uid).collect()
    }

    /// `class=` for status: `fighter/champion:5` (the hero's; several classes joined by `+`:
    /// `fighter/champion:3+wizard:2`), and the party's with a class.
    pub(super) fn class_status(&self) -> String {
        let shown = |v: Vec<(HeroClass, u32)>| v.iter().map(|(hc, l)| format!("{}{}:{l}", hc.class, if hc.subclass.is_empty() { String::new() } else { format!("/{}", hc.subclass) })).collect::<Vec<_>>().join("+");
        let hero = match self.who_classes(Who::Player) {
            v if v.is_empty() => "-".into(),
            v => shown(v),
        };
        let party: Vec<String> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.companion.is_some())
            .filter_map(|e| {
                let v = self.member_classes(e.uid);
                (!v.is_empty()).then(|| format!("{}={}", if e.name.is_empty() { &e.def } else { &e.name }, shown(v)))
            })
            .collect();
        if party.is_empty() {
            hero
        } else {
            format!("{hero}[{}]", party.join(" "))
        }
    }

    /// The choices a level of a class asks for, as (feature id, choice): the subclass (feature id
    /// `subclass`) and the features of the level with a choice.
    pub(super) fn level_choices(c: &ClassDef, level: u32) -> Vec<(String, FeatureChoice)> {
        let mut out = Vec::new();
        if level == c.subclass_level && !c.subclasses.is_empty() {
            out.push(("subclass".to_string(), FeatureChoice::Options { choose: 1, options: c.subclasses.iter().map(|s| s.id.clone()).collect() }));
        }
        if let Some(l) = c.levels.get(level as usize - 1) {
            for f in &l.features {
                if let Some(ch) = c.feature(f).and_then(|x| x.choice.clone()) {
                    out.push((f.clone(), ch));
                }
            }
        }
        out
    }

    /// A party member's stat block from its class and level: its definition's scores (with its
    /// ability score improvements), the class's saving throws and proficiencies, hit points by
    /// the hit die, armor class from its gear (or an unarmored formula), speed, and an attack with
    /// its weapon (proficiency + STR or DEX, the dice + the modifier; Extra Attack as Multiattack).
    pub(super) fn member_block(&self, uid: u32) -> Option<crate::srd::StatBlock> {
        let (hc, level) = self.member_class(uid)?;
        let c = self.project.db.class(&hc.class)?;
        let classes = self.member_classes(uid);
        let e = self.loaded.entities.iter().find(|e| e.uid == uid)?;
        let def = self.project.db.character(&e.def);
        let mut b = def.and_then(|d| d.stats.clone()).unwrap_or_default();
        // (The ability score increases of its feats.)
        for (hc, _) in &classes {
            for v in hc.picks.values() {
                crate::feats::raise(&self.project.db, &mut b.abilities, v);
            }
        }
        // (With its magic items' effects.)
        let t = self.who_traits(Who::Npc(uid)).unwrap_or_else(|| ClassTraits::of(c, level, &hc));
        for (a, amount, max) in &t.ability_bonus {
            let v = b.abilities.score(*a);
            b.abilities.set(*a, (v + amount).min(*max));
        }
        for (a, score) in &t.ability_scores {
            if b.abilities.score(*a) < *score {
                b.abilities.set(*a, *score);
            }
        }
        let m = |a: Ability| b.abilities.modifier(a);
        // Proficiencies: the class's saves and its own, its features'.
        let mut profs: Vec<String> = b.proficiencies.clone();
        profs.extend(c.saves.iter().map(|s| format!("save:{s}")));
        profs.extend(c.proficiencies.iter().cloned());
        profs.extend(classes.iter().skip(1).filter_map(|(hc, _)| self.project.db.class(&hc.class)).flat_map(|c| c.multiclass_proficiencies.iter().cloned()));
        profs.extend(t.proficiencies.iter().cloned());
        profs.sort();
        profs.dedup();
        b.proficiencies = profs;
        let rolls = self.world.companions.iter().find(|x| e.companion.as_ref().is_some_and(|l| l.uid == x.uid && l.map == x.map)).map(|x| x.sheet.hp_rolls.clone()).unwrap_or_default();
        b.hp = crate::progression::max_hp_die(c.hit_die as i32, level, m(Ability::Con), &rolls, t.hp_per_level) + t.hp_extra;
        b.hit_dice = classes.iter().map(|(hc, l)| format!("{l}d{}", self.project.db.class(&hc.class).map_or(c.hit_die, |x| x.hit_die))).collect::<Vec<_>>().join(" + ");
        // Armor class: its body armor and shield (the SRD's table), else the best unarmored formula.
        let worn_armor = |s: crate::defs::EquipSlot| e.equipment.item(s).and_then(|id| self.project.db.item(id)?.armor.as_ref());
        let (worn, body, shield) = crate::srd::equipment::armor_class(worn_armor(crate::defs::EquipSlot::Body), worn_armor(crate::defs::EquipSlot::Offhand), m(Ability::Dex));
        let worn = worn + shield;
        let mut ac = worn;
        if !body {
            for (base, abilities, shield_ok) in &t.armor {
                if *shield_ok || shield == 0 {
                    ac = ac.max(base + abilities.iter().map(|a| m(*a)).sum::<i32>() + shield);
                }
            }
        } else if t.styles.contains(&FightingStyle::Defense) {
            ac += 1;
        }
        // Magic armor's and shield's +N, items' bonuses (a Ring of Protection).
        let plus = |s: crate::defs::EquipSlot| e.equipment.item(s).filter(|_| worn_armor(s).is_some()).map_or(0, |id| self.item_bonus(Who::Npc(uid), id));
        ac += if body { plus(crate::defs::EquipSlot::Body) } else { 0 } + if shield > 0 { plus(crate::defs::EquipSlot::Offhand) } else { 0 } + t.bonus(crate::classes::BonusTo::Ac);
        b.ac = ac;
        b.speed_ft = b.speed_ft.max(5) + t.speed_ft + if body || shield > 0 { 0 } else { t.speed_unarmored_ft };
        // (Its proficiency bonus follows its level: `proficiency_level` reads `cr`.)
        b.cr = level.to_string();
        let prof = crate::srd::abilities::proficiency_bonus(level);
        let w = e.weapon.clone();
        let ranged = w.as_ref().is_some_and(|w| w.ranged.is_some());
        let unarmed = w.is_none();
        let has = |p: crate::defs::WeaponProperty| w.as_ref().is_some_and(|w| w.has(p));
        // (Finesse: the better of STR and DEX; versatile: the larger die with the off-hand free.)
        let mut ability = if has(crate::defs::WeaponProperty::Finesse) { m(Ability::Str).max(m(Ability::Dex)) } else if ranged { m(Ability::Dex) } else { m(Ability::Str) };
        let free_hand = e.equipment.item(crate::defs::EquipSlot::Offhand).is_none();
        let mut dice = w.as_ref().map_or_else(|| "1".to_string(), |w| if w.has(crate::defs::WeaponProperty::Versatile) && !w.versatile.is_empty() && free_hand { w.versatile.clone() } else { w.damage_dice() });
        if unarmed && t.martial_arts {
            ability = ability.max(m(Ability::Dex));
            dice = format!("1d{}", self.who_number(Who::Npc(uid), "martial_arts.dice_value").max(4));
        }
        // The proficiency bonus only with proficiency in the weapon.
        let srd = e.equipment.item(crate::defs::EquipSlot::Weapon).and_then(|id| self.project.db.item(id)).map_or(String::new(), |d| d.srd.clone());
        let proficient = unarmed || w.as_ref().is_none_or(|w| crate::srd::equipment::weapon_proficient(|p| b.proficiencies.iter().any(|x| crate::srd::abilities::proficiency_id(x) == p), w, &srd));
        // (A magic weapon's +N on attack and damage, and the items' bonuses.)
        let magic = e.equipment.item(crate::defs::EquipSlot::Weapon).map_or(0, |id| self.item_bonus(Who::Npc(uid), id));
        let mut bonus = if proficient { prof } else { 0 } + ability + magic + t.bonus(crate::classes::BonusTo::Attack);
        if ranged && t.styles.contains(&FightingStyle::Archery) {
            bonus += 2;
        }
        let dmg = ability + magic + t.bonus(crate::classes::BonusTo::Damage);
        let dice = if dmg == 0 { dice } else { format!("{dice}{dmg:+}") };
        let (range_ft, long_ft) = w.as_ref().and_then(|w| w.ranged.as_ref()).map_or((0, 0), |r| ((r.range.round() as u32) * 5, (if r.long_range > 0.0 { r.long_range } else { r.range * 2.0 }).round() as u32 * 5));
        let reach_ft = if ranged { 0 } else { w.as_ref().map_or(5, |w| w.reach_tiles().max(1) as u32 * 5) };
        let name = w.as_ref().map_or("Unarmed strike".to_string(), |_| e.equipment.item(crate::defs::EquipSlot::Weapon).and_then(|i| self.project.db.item(i)).map_or("Attack".into(), |i| i.name.clone()));
        b.attacks = vec![crate::srd::StatAttack { name, bonus, dice, damage_type: w.as_ref().and_then(|w| w.damage_type), reach_ft, range_ft, long_ft, ..Default::default() }];
        b.multiattack = t.attacks;
        b.resistances.extend(t.resistances.iter().cloned());
        // Its race, as the hero's (0.44): darkvision, size, walking speed, its resistances (and a chosen ancestry's),
        // the skills and tools it gives. (Its ability scores are its definition's: no racial increase on them.)
        if let Some((r, choices)) = self.member_race(uid) {
            let h = crate::races::build_hero(Some(&*r), &crate::srd::RulesSettings { proficiencies: Vec::new(), ..Default::default() }, None, &choices, None, None);
            b.darkvision_ft = b.darkvision_ft.max(r.darkvision_ft);
            if let Some(size) = crate::srd::Size::parse(&r.size_of(&choices)) {
                b.size = size;
            }
            if r.walk_ft > 0 {
                b.speed_ft = r.walk_ft + t.speed_ft + if body || shield > 0 { 0 } else { t.speed_unarmored_ft };
            }
            for x in h.resistances {
                if !b.resistances.contains(&x) {
                    b.resistances.push(x);
                }
            }
            for p in h.proficiencies {
                if !b.proficiencies.iter().any(|q| crate::srd::abilities::proficiency_id(q) == p) {
                    b.proficiencies.push(p);
                }
            }
            if r.hp_per_level != 0 {
                b.hp += r.hp_per_level * level as i32;
            }
        }
        b.immunities.extend(t.immunities.iter().cloned());
        b.condition_immunities.extend(t.condition_immunities.iter().cloned());
        Some(b)
    }

    /// A party member's hit points follow its class and level (after joining, a level-up, a
    /// choice): the max from its stat block (less what its contagions took), healed by as much as the max grew.
    pub(super) fn refresh_member(&mut self, uid: u32) {
        let Some(b) = self.member_block(uid) else { return };
        let max = (b.hp - self.disease_hp_lost(Who::Npc(uid))).max(1);
        if let Some(e) = self.loaded.entities.iter_mut().find(|e| e.uid == uid) {
            let grew = (max - e.max_hp).max(0);
            e.max_hp = max;
            e.hp = (e.hp + grew).min(e.max_hp);
        }
    }

}
