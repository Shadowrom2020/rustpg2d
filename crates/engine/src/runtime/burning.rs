//! Props with object statistics in fights and on fire (`objects.rs` has the rest). In a fight an attack chosen for one, a flask thrown at
//! it and a fire spell's bolt go at its armor class. What sets things alight (alchemist's fire, a fire elemental's aura, Fireball:
//! `SpellPart::Ignites`) sets one of cloth or wood on fire (SRD 5.2.1, *Burning*: "a burning creature or object"): 1d4 fire damage once
//! a round, at the round's end in a fight and every six seconds of play outside one, until it breaks, stands in water, or somebody
//! puts it out; in the rain it burns for one round. A fire never goes from one thing to the next by itself.

use gfx::prelude::*;

use super::combat::{Aloft, ShotLook};
use super::turns::casting::CastAt;
use super::turns::{roll_damage, AttackSpec, TurnAct};
use super::who::Who;
use super::Game;
use crate::path::TilePos;
use crate::skills::{SpellDef, SpellPart};
use crate::srd::combat::{attack, crit_dice, AttackRoll};
use crate::srd::conditions::{self, Buff};
use crate::srd::{DamageType, Mode};

/// Seconds from one 1d4 of a burning object to the next: a round.
const ROUND: f64 = conditions::ROUND as f64;

/// Damage of a hit, by its types.
type Parts = Vec<(i32, Option<DamageType>)>;

impl AttackSpec {
    /// Whether a hit of it sets alight (alchemist's fire, a magmin's Touch, a fire elemental's Burn).
    fn ignites(&self) -> bool {
        let fire = |b: &Option<Buff>| *b == Some(Buff::Burning);
        self.effect.as_ref().is_some_and(|e| fire(&e.buff)) || self.riders.iter().any(|r| fire(&r.after.buff) || r.after.buffs.contains(&Buff::Burning))
    }
}

impl Game {
    // ------------------------------------------------------------------------- where they are

    /// The object (a prop with object statistics that isn't broken) on tile `t`.
    pub(super) fn object_at(&self, t: TilePos) -> Option<usize> {
        (0..self.loaded.entities.len()).find(|&i| self.object_of(i).is_some() && self.entity_tiles(i).contains(&t))
    }

    /// The objects that stand on any of `tiles`.
    fn objects_on(&self, tiles: &[TilePos]) -> Vec<usize> {
        (0..self.loaded.entities.len()).filter(|&i| self.object_of(i).is_some() && self.entity_tiles(i).iter().any(|t| tiles.contains(t))).collect()
    }

    /// Whether nothing (a wall, another tall thing) stands between tile `from` and object `i`.
    fn clear_to_object(&self, from: TilePos, i: usize) -> bool {
        let ts = self.ts();
        let mid = |p: TilePos| vec2((p.0 as f32 + 0.5) * ts, (p.1 as f32 + 0.5) * ts);
        let own = self.entity_tiles(i);
        own.iter().any(|t| crate::grid::line_tiles(mid(from), mid(*t), ts).filter(|p| *p != from && !own.contains(p)).all(|p| !self.blocks_shot(p.0, p.1)))
    }

    /// Tiles from `who`'s space to object `i`.
    fn object_dist(&self, who: Who, i: usize) -> i32 {
        self.entity_tiles(i).into_iter().map(|t| self.dist_to(who, t)).min().unwrap_or(i32::MAX)
    }

    /// Prop `i`'s name as the player reads it.
    pub(super) fn object_name(&self, i: usize) -> String {
        self.project.db.prop(&self.loaded.entities[i].def).map_or(String::new(), |d| crate::lang::tr(&d.name).to_string())
    }

    /// Said in the fight's log, or outside a fight as a toast.
    fn said_of_object(&mut self, line: String) {
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
    }

    // ------------------------------------------------------------------------- attacks on them

    /// The current fighter attacks the object on tile `t` (Attack chosen, the cursor on it): with the first of its attacks that reaches
    /// it, or the weapon thrown when Attack › Throw was chosen or it has nothing else (a flask).
    pub(super) fn strike_object_at(&mut self, t: TilePos) -> Result<(), &'static str> {
        self.strike_object_with(t, false)
    }

    /// [`Self::strike_object_at`]; `harming`: only with an attack that can do it any harm (the AI's choice).
    pub(super) fn strike_object_with(&mut self, t: TilePos, harming: bool) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let (who, throw) = (c.current().who, c.attack_mode == Some(true));
        let i = self.object_at(t).ok_or("No one there")?;
        self.act_ready(TurnAct::Attack)?;
        if self.harmless(who) {
            return Err("Not in this shape");
        }
        let (dist, clear) = (self.object_dist(who, i), self.clear_to_object(self.who_tile(who), i));
        let mut specs = if throw { self.attack_specs(who) } else { self.plain_specs(who) };
        let object = self.object_of(i).filter(|_| harming);
        specs.retain(|s| (!throw || s.thrown) && !s.net && self.attack_fits(who, s) && object.as_ref().is_none_or(|o| s.can_harm_object(o)));
        let near = |s: &&AttackSpec| if s.ranged { dist <= s.long.max(s.range) } else { dist <= s.reach.max(1) };
        if !specs.iter().any(|s| near(&s)) {
            return Err("Out of reach");
        }
        let spec = specs.iter().filter(near).filter(|s| clear || (!s.ranged && dist <= 1)).min_by_key(|s| s.ranged == (dist <= 1)).cloned().ok_or("No line of sight")?;
        if !self.pay_ammo(who, &spec) {
            return Err("Out of ammunition");
        }
        self.start_fight_strike(who);
        self.attack_object(who, i, &spec);
        self.attack_spent(who, &spec);
        if let Some(c) = &mut self.fight {
            c.attack_mode = None;
            if spec.loading {
                c.turn.attacks_left = 0;
            }
        }
        Ok(())
    }

    /// Outside a fight, with a flask that bursts in the hero's hand (`Weapon::burst_save`): thrown at the object they aim at (`aim`, a point
    /// of the map; else the nearest ahead, towards `dir`). Nothing is thrown where there is none.
    pub(super) fn throw_at_object(&mut self, aim: Option<Vec2>, dir: Vec2) {
        let who = Who::HERO;
        let Some(spec) = self.attack_specs(who).into_iter().find(|s| s.burst_save.is_some()) else { return };
        let (from, me, ts) = (self.who_tile(who), self.player().pos, self.ts());
        let rate = |i: usize| {
            let mid = self.loaded.entities[i].body.rect().center();
            match aim {
                Some(p) => Some(mid.distance(p)).filter(|d| *d <= ts),
                None => ((mid - me).angle_to(dir).abs() <= 0.5).then(|| mid.distance(me)),
            }
        };
        let reach = spec.long.max(spec.range);
        let near = (0..self.loaded.entities.len()).filter(|&i| self.object_of(i).is_some() && self.object_dist(who, i) <= reach && self.clear_to_object(from, i));
        match near.filter_map(|i| rate(i).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1)) {
            Some((i, _)) => self.attack_object(who, i, &spec),
            None => self.ui.toast(crate::lang::tr_ui("There is nothing to throw it at.").into_owned()),
        }
    }

    /// `who`'s attack `spec` on object `i`: the roll against its armor class, the damage past its threshold (it makes no saving throw:
    /// all of it; nothing by what harms only kinds of creatures, holy water), and what sets alight sets it alight.
    fn attack_object(&mut self, who: Who, i: usize, spec: &AttackSpec) {
        let Some(o) = self.object_of(i) else { return };
        let mode = if spec.disadvantage || (spec.ranged && self.object_dist(who, i) > spec.range) { Mode::Disadvantage } else { Mode::Normal };
        let roll = attack(spec.bonus, o.armor_class(), mode, spec.crit_on, false);
        let mut parts: Parts = Vec::new();
        let harmed = spec.harms.is_empty();
        if roll.hit && harmed {
            let dice = |d: &str| if roll.crit { crit_dice(d) } else { d.to_string() };
            if !spec.dice.trim().is_empty() {
                parts.push((roll_damage(&dice(&spec.dice), spec.reroll_low), spec.damage_type));
            }
            parts.extend(spec.extra.iter().filter(|x| x.moved_ft == 0).map(|x| (roll_damage(&dice(&x.dice), false), x.damage_type)));
        }
        let with = if spec.thrown { self.thrown_item_name(who, spec) } else { crate::lang::tr(&spec.name) };
        self.faces_object(who, i);
        self.audio.play(&self.project.config.sfx.attack);
        if let Some(p) = &spec.projectile {
            let hand = self.body_points(who, spec.offhand).0;
            self.flies_at_object(hand, i, roll.hit, p.clone());
        }
        if spec.thrown {
            let at = self.entity_tiles(i).first().copied().unwrap_or(self.who_tile(who));
            self.leaves_hand(who, (at, 1), spec, "");
        }
        self.lands_on_object(who, i, &with, &roll, &parts, spec.ignites() && harmed);
        if roll.hit && !harmed {
            let name = self.object_name(i);
            self.say_no_effect(&name);
        }
    }

    /// An attack's `roll` on object `i` is said and its damage done; one that sets alight (`fire`) sets it alight.
    fn lands_on_object(&mut self, who: Who, i: usize, with: &str, roll: &AttackRoll, parts: &[(i32, Option<DamageType>)], fire: bool) {
        let dealt = self.object_of(i).map_or(0, |o| o.taken(parts));
        let result = if roll.hit { format!("{}, {dealt}", crate::lang::tr_ui("hit")) } else { crate::lang::tr_ui("miss").into_owned() };
        let with = if with.is_empty() { String::new() } else { format!(" ({with})") };
        let line = format!("{} > {}{with}: {}: {result}", self.who_name(who), self.object_name(i), roll.text());
        self.fight_log(line);
        if !roll.hit {
            self.miss_number((self.loaded.entities[i].body.pos, self.ts() * 0.6));
            return;
        }
        let hit = self.project.config.sfx.hit.clone();
        self.sound_from(&hit, self.loaded.entities[i].body.pos);
        self.damage_object(i, dealt);
        if fire {
            self.ignite_object(i);
        }
    }

    /// `who` turns to object `i`.
    pub(super) fn faces_object(&mut self, who: Who, i: usize) {
        let d = self.loaded.entities[i].body.pos - self.who_pos(who);
        if let Some(f) = crate::entity::Facing::from_vec(d.x, d.y) {
            match self.who_index(who) {
                None => self.player_mut().facing = f,
                Some(k) => self.loaded.entities[k].body.facing = f,
            }
        }
    }

    /// A shot from `from` at the middle of object `i` (past it on a miss).
    fn flies_at_object(&mut self, from: Aloft, i: usize, hit: bool, look: ShotLook) {
        let g = self.loaded.entities[i].body.pos;
        self.fly_visual(from, Aloft { ground: g, height: self.deck_height(g) + self.ts() * 0.4 }, hit, 1.0, look);
    }

    // ------------------------------------------------------------------------- spells

    /// A spell whose bolt may go at the object on tile `t`: one that lights things (Fire Bolt: "a creature or an object").
    pub(super) fn may_strike_object(&self, d: &SpellDef, t: TilePos) -> bool {
        d.area.is_none() && d.ignites().is_some() && d.parts.iter().any(|p| matches!(p, SpellPart::Attack { .. })) && self.object_at(t).is_some()
    }

    /// Whether `who` sees the object on tile `t` for a bolt; true where none stands.
    pub(super) fn sees_object_at(&self, who: Who, t: TilePos) -> bool {
        self.object_at(t).is_none_or(|i| self.clear_to_object(self.who_tile(who), i))
    }

    /// What a spell that lights things (`SpellPart::Ignites`) does to objects: its bolt aimed at tile `point`, where nobody stands, rolls
    /// against the object's armor class; its area sets alight what can burn in it, and with `damage` hurts every object there
    /// (`rolled`, by its parts: they make no saves). What walls it off is spared, as creatures are.
    pub(super) fn spell_on_objects(&mut self, who: Who, d: &SpellDef, lvl: u32, targets: &[Who], point: Option<TilePos>, rolled: &[Option<i32>]) {
        let Some(damage) = d.ignites() else { return };
        let dice: Vec<(usize, String, Option<DamageType>)> = d.parts.iter().enumerate().filter_map(|(k, p)| if let SpellPart::Damage { by_level, damage_type } = p { crate::skills::dice_at(by_level, lvl).map(|x| (k, self.spell_dice(who, x), *damage_type)) } else { None }).collect();
        if d.area.is_none() {
            let Some(i) = point.filter(|p| targets.is_empty() && self.breakable_at(*p).is_none() && self.may_strike_object(d, *p)).and_then(|p| self.object_at(p)) else { return };
            let ac = self.object_of(i).map_or(10, |o| o.armor_class());
            let roll = attack(self.spell_attack_bonus(who), ac, Mode::Normal, 20, false);
            let bonus = self.spell_damage_bonus(who, d);
            let of = |(n, (_, x, t)): (usize, &(usize, String, Option<DamageType>))| {
                let x = if n == 0 && bonus != 0 { format!("{x}{bonus:+}") } else { x.clone() };
                (roll_damage(&if roll.crit { crit_dice(&x) } else { x }, false), *t)
            };
            let parts: Parts = if roll.hit { dice.iter().enumerate().map(of).collect() } else { Vec::new() };
            self.faces_object(who, i);
            if let Some(p) = &d.visual.projectile {
                let hand = self.body_points(who, false).0;
                self.flies_at_object(hand, i, roll.hit, ShotLook::Frames(p.clone()));
            }
            self.lands_on_object(who, i, &crate::lang::tr(&d.name), &roll, &parts, true);
            return;
        }
        let Some(at) = point.or_else(|| (d.range == crate::skills::SpellRange::Caster).then(|| self.who_tile(who))) else { return };
        let (tiles, from) = (self.area_tiles(who, d, at), self.spell_origin(who, d, Some(at)));
        let parts: Parts = dice.iter().map(|(k, x, t)| (rolled.get(*k).copied().flatten().unwrap_or_else(|| roll_damage(x, false)), *t)).collect();
        for i in self.objects_on(&tiles) {
            if !self.clear_to_object(from, i) {
                continue;
            }
            if damage {
                let dealt = self.object_of(i).map_or(0, |o| o.taken(&parts));
                let line = format!("{} ({}): {dealt}", self.object_name(i), crate::lang::tr(&d.name));
                self.fight_log(line);
                self.damage_object(i, dealt);
            }
            self.ignite_object(i);
        }
    }

    /// The ball of fire of `source` (Flaming Sphere) came to rest, sent to tile `aimed`: what can burn and is touched by it starts
    /// burning: what is on its tile, and what it was sent at and stopped against.
    pub(super) fn sphere_touches(&mut self, source: &str, aimed: TilePos) {
        let Some(at) = self.areas.iter().find(|a| a.source == source && a.effect.rolls > 0 && a.map == self.loaded.map.name).filter(|a| self.project.db.spell(&a.spell).is_some_and(|d| d.ignites().is_some())).map(|a| a.center) else { return };
        let mut tiles = vec![at];
        if at.0.abs_diff(aimed.0).max(at.1.abs_diff(aimed.1)) <= 1 {
            tiles.push(aimed);
        }
        self.ignite_on(&tiles);
    }

    /// What can burn on `tiles` starts burning (a fire elemental's Fire Aura).
    pub(super) fn ignite_on(&mut self, tiles: &[TilePos]) {
        for i in self.objects_on(tiles) {
            self.ignite_object(i);
        }
    }

    // ------------------------------------------------------------------------- on fire

    /// Prop `i` starts burning: one of a stuff that burns, not in water, not on fire already. True when it does.
    pub(super) fn ignite_object(&mut self, i: usize) -> bool {
        if !self.object_of(i).is_some_and(|o| o.burns()) || self.loaded.entities[i].prop.burning.is_some() || self.object_in_water(i) {
            return false;
        }
        self.loaded.entities[i].prop.burning = Some(self.world.clock.play_clock + ROUND);
        self.persist(i);
        let line = format!("{} {}", self.object_name(i), crate::lang::tr_ui("starts burning"));
        self.said_of_object(line);
        true
    }

    /// Whether prop `i` is on fire.
    pub(super) fn object_burns(&self, i: usize) -> bool {
        self.loaded.entities[i].prop.burning.is_some()
    }

    fn object_in_water(&self, i: usize) -> bool {
        self.water_at(self.tile_of(self.loaded.entities[i].body.pos))
    }

    /// The fires on this map's objects burn on: every round that has passed since the last look takes 1d4 fire damage off each
    /// (`WorldState.clock.play_clock`: a fight's round moves it on by six seconds, play outside one by its own seconds; also those that
    /// passed while the party was on another map). One that stands in water goes out; where it rains the fire does its damage once more and is out.
    pub(super) fn burn_objects(&mut self) {
        let (now, rain) = (self.world.clock.play_clock + 0.01, self.rained_on());
        for i in 0..self.loaded.entities.len() {
            let Some(due) = self.loaded.entities[i].prop.burning else { continue };
            let Some(o) = self.object_of(i) else {
                self.loaded.entities[i].prop.burning = None;
                continue;
            };
            if self.object_in_water(i) {
                self.object_doused(i, "the water puts out the fire");
                continue;
            }
            if due > now {
                continue;
            }
            let rounds = ((now - due) / ROUND).floor() + 1.0;
            self.loaded.entities[i].prop.burning = Some(due + rounds * ROUND);
            let left = self.object_hp(i).map_or(0, |h| h.0);
            let mut dealt = 0;
            for _ in 0..if rain { 1 } else { rounds.min(1000.0) as u32 } {
                dealt += o.damage_taken(crate::srd::dice::die(4) as i32, Some(DamageType::Fire));
                if dealt >= left {
                    break;
                }
            }
            let line = format!("{}: {} {dealt}", self.object_name(i), crate::lang::tr_ui("Burning"));
            self.fight_log(line);
            self.damage_object(i, dealt);
            if rain && self.object_burns(i) {
                self.object_doused(i, "the rain puts out the fire");
            }
            self.persist(i);
        }
    }

    /// `secs` went by at once (a rest, a journey's step), off the clock the fires go by: they burnt on all the same, on every map.
    pub(super) fn fires_burn_on(&mut self, secs: f64) {
        for e in self.loaded.entities.iter_mut() {
            if let Some(due) = e.prop.get_mut().and_then(|p| p.burning.as_mut()) {
                *due -= secs;
            }
        }
        for st in self.world.maps.entities.values_mut().flat_map(|m| m.values_mut()) {
            if let Some(due) = &mut st.burning {
                *due -= secs;
            }
        }
    }

    /// The fire on object `i` is out, without a word.
    fn object_fire_out(&mut self, i: usize) {
        self.loaded.entities[i].prop.burning = None;
        self.persist(i);
    }

    /// Water or rain puts out the fire on object `i` (`why`, a runtime text).
    fn object_doused(&mut self, i: usize, why: &'static str) {
        self.object_fire_out(i);
        let line = format!("{}: {}", self.object_name(i), crate::lang::tr_ui(why));
        self.said_of_object(line);
    }

    /// Water falls within `radius` tiles of tile point `at` (Create Water's rain, Sleet Storm: "exposed flames in the area are doused"):
    /// the fires on creatures and objects there go out.
    pub(super) fn douse_at(&mut self, at: Vec2, radius: f32) {
        let ts = self.ts();
        let wet = |p: Vec2| (p / ts - vec2(0.0, 0.5)).distance(at) <= radius + 0.5;
        for i in 0..self.loaded.entities.len() {
            if self.loaded.entities[i].prop.burning.is_some() && wet(self.loaded.entities[i].body.pos) {
                self.object_doused(i, "the water puts out the fire");
            }
        }
        self.douse_creatures(|g, w| wet(g.who_pos(w)));
    }

    /// `who` beats out the fire on object `i` beside it: its action in a fight (*Help* aimed at it), at once outside one (E).
    pub(super) fn put_out_object(&mut self, who: Who, i: usize) -> Result<(), &'static str> {
        if self.loaded.entities[i].prop.burning.is_none() {
            return Err("No one there");
        }
        if let Some(c) = &self.fight {
            if c.turn.action {
                return Err("Action used");
            }
            if self.object_dist(who, i) > 1 {
                return Err("Out of reach");
            }
        }
        self.faces_object(who, i);
        self.object_fire_out(i);
        if let Some(c) = &mut self.fight {
            c.turn.action = true;
        }
        let line = format!("{}: {} {}", self.object_name(i), self.who_name(who), crate::lang::tr_ui("puts out the fire"));
        self.said_of_object(line);
        Ok(())
    }

    /// Whether spell `d` aimed at `at` goes at an object the caster can't see.
    pub(super) fn object_hidden(&self, who: Who, d: &SpellDef, at: CastAt) -> bool {
        matches!(at, CastAt::Tile(t) if self.may_strike_object(d, t) && self.breakable_at(t).is_none() && !self.sees_object_at(who, t))
    }

    /// Flames on the props that burn.
    pub(super) fn draw_object_fires(&self) {
        for e in self.loaded.entities.iter().filter(|e| e.active && e.prop.burning.is_some()) {
            // (Over the middle of its footprint, as wide as it is; low: a chest is no figure.)
            let (mid, size) = (e.body.rect().center(), (e.body.hitbox.x / 26.0).clamp(0.9, 3.0));
            self.upright(mid, || self.draw_flames(mid, size, (6.0, 2.0), e.uid));
        }
    }

    /// `burning=` for status: the props on fire, `name@x,y` (the definition id when unnamed).
    pub(super) fn burning_status(&self) -> Vec<String> {
        let on = self.loaded.entities.iter().filter(|e| e.active && e.prop.burning.is_some());
        on.map(|e| {
            let t = self.tile_of(e.body.pos);
            format!("{}@{},{}", if e.name.is_empty() { &e.def } else { &e.name }, t.0, t.1)
        })
        .collect()
    }
}
