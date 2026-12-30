//! What a fight asks of anyone in it by [`Who`]: place, name, hit points, conditions, armour, speed (`Game::who_*`). Who is who itself, and
//! what is asked of the hero and a party member also outside fights, is `runtime/who.rs`.

use super::*;

impl Game {
    // ------------------------------------------------------------------------- who is who

    /// `who`'s place in the map's list, for what goes by index: None for the hero (who stands apart in it, `who.rs`) and for
    /// anyone gone (a summoned creature that vanished this frame too).
    pub(in crate::runtime) fn who_index(&self, who: Who) -> Option<usize> {
        self.loaded.entities.iter().position(|e| e.who() == who && !e.gone)
    }

    pub(in crate::runtime) fn who_pos(&self, who: Who) -> Vec2 {
        self.body(who).map_or(Vec2::ZERO, |b| b.pos)
    }

    pub(in crate::runtime) fn who_tile(&self, who: Who) -> TilePos {
        feet_tile(self.who_pos(who), self.ts())
    }

    /// How many tiles across `who` takes (1; Large 2, Huge 3, Gargantuan 4).
    pub(in crate::runtime) fn space_n(&self, who: Who) -> i32 {
        rules::space_tiles(self.who_size(who))
    }

    /// The top-left tile of `who`'s space.
    pub(in crate::runtime) fn space_anchor(&self, who: Who) -> TilePos {
        rules::space_anchor(self.who_tile(who), self.space_n(who))
    }

    /// Every tile of `who`'s space.
    pub(in crate::runtime) fn who_space(&self, who: Who) -> Vec<TilePos> {
        rules::footprint(self.space_anchor(who), self.space_n(who))
    }

    /// The distance in tiles between two fighters' spaces (1 = next to each other).
    pub(in crate::runtime) fn who_dist(&self, a: Who, b: Who) -> i32 {
        // (One of them inside a creature: `swallow.rs`.)
        self.inside_dist(a, b).unwrap_or_else(|| rules::space_dist(self.space_anchor(a), self.space_n(a), self.space_anchor(b), self.space_n(b)))
    }

    /// The distance in tiles from `who`'s space to tile `t`.
    pub(in crate::runtime) fn dist_to(&self, who: Who, t: TilePos) -> i32 {
        rules::space_dist(self.space_anchor(who), self.space_n(who), t, 1)
    }

    /// Where the feet of an `n`-tile creature stand when its space's top-left tile is `anchor`.
    pub(in crate::runtime) fn space_feet(&self, anchor: TilePos, n: i32) -> Vec2 {
        let feet = feet_spot(rules::space_feet_tile(anchor, n), self.ts());
        // (An even width: the feet on the line between the two middle columns.)
        if n % 2 == 0 {
            feet - vec2(self.ts() * 0.5, 0.0)
        } else {
            feet
        }
    }

    pub(in crate::runtime) fn who_name(&self, who: Who) -> String {
        // (The hero's name is the player's, no definition's.)
        match who.npc() {
            None => self.world.person.name.clone(),
            Some(uid) => self.entity_display_name(uid).unwrap_or_else(|| "?".into()),
        }
    }

    pub(in crate::runtime) fn who_conditions(&self, who: Who) -> &[crate::srd::ActiveCondition] {
        match self.sheet(who) {
            Some(s) => &s.effects,
            None => self.loaded.entities.who(who).map_or(&[], |e| &e.person.own_effects),
        }
    }

    pub(in crate::runtime) fn who_conditions_mut(&mut self, who: Who) -> Option<&mut Vec<crate::srd::ActiveCondition>> {
        if self.sheet(who).is_some() {
            return self.sheet_mut(who).map(|s| &mut s.effects);
        }
        self.loaded.entities.who_mut(who).map(|e| &mut e.person.own_effects)
    }

    /// A character's stat block, or one made from its old real-time values (AC 10 + defense,
    /// HP); a block without attacks gets one with its weapon or its damage.
    pub(in crate::runtime) fn who_block(&self, who: Who) -> Option<crate::srd::StatBlock> {
        // The hero has none, but in a beast's shape (Wild Shape, Polymorph).
        if who == Who::HERO {
            return self.hero_form_block();
        }
        // A party member in its Wild Shape: the beast's block (0.44); with a class: its class's block.
        if let Some(b) = self.member_form_block(who) {
            return Some(b);
        }
        // (Polymorphed, it is the beast, whatever its class.)
        if let Some(uid) = who.npc().filter(|_| !self.in_spell_shape(who)) {
            if let Some(b) = self.member_block(uid) {
                return Some(b);
            }
        }
        let i = self.who_index(who)?;
        let e = &self.loaded.entities[i];
        // (A combatant without a stat block fights as the SRD's commoner: the project check says so.)
        let mut block = self.stat_block(e).cloned().unwrap_or_else(crate::srd::commoner);
        if block.attacks.is_empty() {
            // Without attacks of its own: the weapon in its hand, else an unarmed strike.
            let w = e.fighter.weapon.clone().unwrap_or_else(crate::defs::Weapon::unarmed);
            let ranged = w.ranged.as_ref().map(|r| (r.range.round() as u32 * 5, if r.long_range > 0.0 { r.long_range } else { r.range * 2.0 }.round() as u32 * 5));
            // The attack bonus and damage a stat block of its strength would have: proficiency + STR or DEX.
            let ability = if ranged.is_some() || (w.has(crate::defs::WeaponProperty::Finesse) && block.abilities.modifier(crate::srd::Ability::Dex) > block.abilities.modifier(crate::srd::Ability::Str)) { crate::srd::Ability::Dex } else { crate::srd::Ability::Str };
            let m = block.abilities.modifier(ability);
            let bonus = crate::srd::abilities::proficiency_bonus(block.proficiency_level()) + m;
            block.attacks.push(crate::srd::StatAttack {
                name: String::new(),
                bonus,
                dice: if m == 0 { w.damage_dice() } else { format!("{}{m:+}", w.damage_dice()) },
                damage_type: w.damage_type,
                reach_ft: if ranged.is_some() { 0 } else { w.reach_tiles().max(1) as u32 * 5 },
                range_ft: ranged.map_or(0, |r| r.0),
                long_ft: ranged.map_or(0, |r| r.1),
                anim: w.hit_anim.clone(),
                ..Default::default()
            });
        }
        if block.speed_ft == 0 {
            block.speed_ft = 30;
        }
        self.add_own_class(e.uid, &mut block);
        Some(block)
    }

    /// Armor class: the hero's, a stat block's.
    pub(in crate::runtime) fn who_ac(&self, who: Who) -> i32 {
        match who {
            // (The hero's counts the spells' buffs already.)
            Who::HERO => self.armor_class(),
            // (Spells: Shield of Faith, Mage Armor, Haste.)
            _ => self.buff_ac(who, self.who_block(who).map_or(10, |b| b.ac)),
        }
    }

    /// Speed in feet, after conditions (0 when it can't move).
    pub(in crate::runtime) fn who_speed(&self, who: Who) -> u32 {
        // (Inside a creature there is nowhere to go.)
        if self.swallowed(who) {
            return 0;
        }
        let base = self.who_base_speed(who);
        let r = conditions::rules(self.who_conditions(who));
        // Dragging a grappled creature: half speed, unless it is two sizes smaller or more.
        let dragging = self.fight.as_ref().and_then(|c| c.fighter(who)).and_then(|f| f.grappling).is_some_and(|g| rules::dragging_halves(self.who_size(who), self.who_size(g)));
        let drag = if dragging { 0.5 } else { 1.0 };
        // (Exhaustion: 5 ft less a level, SRD 5.2.1; a Slow mastery's 10 ft; then crawling or a drag
        // halves what is left.)
        (self.buff_speed(who, base).saturating_sub(r.speed_less_ft + self.mastery_slow_ft(who)) as f32 * r.speed * drag).round() as u32
    }

    /// [`Game::who_speed`] before what holds or hastens it now.
    pub(super) fn who_base_speed(&self, who: Who) -> u32 {
        match who {
            // (The class: Fast Movement, Unarmored Movement without armor and shield.)
            Who::HERO => self.hero_speed_ft(),
            // (Fliers fly at their best speed, over water, pits and low obstacles; a party member's own load: over its
            // capacity 5 ft, over twice it none, as the hero's.)
            _ => self.who_load(who).speed(self.who_block(who).map_or(30, |b| b.speed_ft.max(b.speeds.fly))),
        }
    }

    pub(super) fn who_dex(&self, who: Who) -> i32 {
        self.who_mod(who, Ability::Dex)
    }

    /// What an initiative roll adds: the Dexterity modifier, a stat block's Initiative entry (SRD 5.2.1) for others.
    pub(in crate::runtime) fn who_initiative(&self, who: Who) -> i32 {
        match who {
            Who::HERO => self.who_dex(who),
            _ => self.who_block(who).map_or(0, |b| b.initiative_bonus()),
        }
    }

    /// The score `who`'s jump distance goes by: its Strength, or its Dexterity when that is higher and a feature lets it
    /// (Second-Story Work, SRD 5.2.1).
    pub(in crate::runtime) fn who_jump_score(&self, who: Who) -> i32 {
        let scores = self.who_abilities(who);
        let by_dex = self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::JumpByDexterity).then_some(())).is_some();
        scores.score(Ability::Str).max(if by_dex { scores.score(Ability::Dex) } else { 0 })
    }

    /// Whether `who` climbs without a check: a stat block's climbing speed, a feature's (Second-Story Work), Spider Climb.
    pub(in crate::runtime) fn who_climbs(&self, who: Who) -> bool {
        self.who_block(who).is_some_and(|b| b.speeds.climb > 0)
            || self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::ClimbSpeed).then_some(())).is_some()
            || conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::SpiderClimb))
    }

    /// How many times farther a fighter jumps (the *Jump* spell: three).
    pub(in crate::runtime) fn who_jump_times(&self, who: Who) -> f32 {
        conditions::buffs(self.who_conditions(who)).find_map(|b| if let conditions::Buff::Jump { times } = b { Some(*times) } else { None }).unwrap_or(1.0).max(1.0)
    }

    /// The hit points `who` has at most.
    pub(in crate::runtime) fn who_max_hp(&self, who: Who) -> i32 {
        match who {
            // (The hero's is worked out from class, scores and contagions; an entity keeps its own.)
            Who::HERO => self.player_max_hp(),
            _ => self.who_index(who).map_or(0, |i| self.loaded.entities[i].max_hp),
        }
    }
}
