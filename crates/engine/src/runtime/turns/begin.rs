//! A fight's start ([`Game::start_combat`]): who takes part, initiative, everyone onto the grid; who joins it later.

use super::*;

impl Game {
    // --------------------------------------------------------------------- start and end

    /// Starts a fight: everyone hostile to the party within reach of it, the party and its allies.
    /// `surprise`: the hero struck first, so enemies that hadn't noticed them lose round 1.
    /// `aware`: only enemies that know of the party take part (those that notice it, and with
    /// `surprise` those the hero sees); the others join later when they notice it. Without it
    /// (*Start fight*) every hostile character near joins.
    pub(in crate::runtime) fn start_combat(&mut self, surprise: bool, aware: bool) -> bool {
        if self.fight.is_some() {
            return self.join_fight(aware);
        }
        if !self.combat_on() || self.game_over.is_some() || self.on_title() {
            return false;
        }
        // (In the air over a gap: it starts once the hero has landed.)
        if self.hero_jumping() {
            return false;
        }
        let ts = self.ts();
        // (Near the hero, or near a member walked alone (`walking.rs`): the fight starts where it is.)
        let (here, walker) = (self.player().pos, self.walked_body().pos);
        let near = |p: Vec2| p.distance(here) <= JOIN_TILES * ts || p.distance(walker) <= JOIN_TILES * ts;
        let mut order: Vec<Fighter> = Vec::new();
        let fighter = new_fighter;
        order.push(fighter(Who::HERO, Side::Party, false));
        let mut enemies = Vec::new();
        let mut unnoticed = Vec::new();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            // (Every party member on the map joins, however far: they tell each other as a free action, 0.44;
            // summoned creatures only near.)
            let member = e.companion.is_some() && e.summon.is_none();
            if !e.active || e.kind != EntityKind::Character || e.max_hp <= 0 || (self.hp_of(e) <= 0 && !self.lies_dying(e.who())) || !(member || near(e.body.pos)) {
                continue;
            }
            if e.companion.is_some() {
                let ai = e.companion.as_ref().is_some_and(|l| l.ai);
                order.push(fighter(e.who(), Side::Party, ai));
            } else if e.hostile {
                if aware && !self.takes_part(i, surprise) {
                    continue;
                }
                // (One who runs from the party is out of it, unless it is the one attacked: `nerve.rs`.)
                if self.runs_from_fight(i) && self.turns.opening.as_ref().is_none_or(|o| o.1 != Some(e.uid)) {
                    continue;
                }
                // (Noticed across a chasm it can't cross and with nothing to shoot: no fight.)
                if aware && !surprise && !self.can_get_at_party(e.who()) {
                    continue;
                }
                // (The hero started it: who hadn't noticed them yet.)
                if surprise && !self.aware_of_party(i) {
                    unnoticed.push(e.uid);
                }
                // (Who is surprised is decided once the fight is set up: Stealth rolls.)
                order.push(fighter(e.who(), Side::Enemy, true));
                enemies.push(e.faction);
            }
        }
        if enemies.is_empty() {
            return false;
        }
        // Characters of factions hostile to the enemies fight beside the party (the guards).
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if !e.active || e.kind != EntityKind::Character || e.max_hp <= 0 || self.hp_of(e) <= 0 || e.hostile || e.companion.is_some() || !near(e.body.pos) || self.keeps_out(i) {
                continue;
            }
            if e.faction.is_some() && enemies.iter().any(|f| self.factions.hostile(e.faction, *f)) {
                order.push(fighter(e.who(), Side::Party, true));
            }
        }
        // (Initiative is rolled once surprise is known: `roll_initiative`.)
        self.dying_into_fight(&mut order);
        self.onto_grid(&mut order);
        let c = self.fresh_combat(order, unnoticed);
        self.fight = Some(Box::new(c));
        if crate::perf::on() {
            self.perf.borrow_mut().round_began = crate::perf::since_start_ms();
        }
        self.ui.toast(crate::lang::tr_ui("Fight!").into_owned());
        // Surprise (the SRD's): the hero's side struck first while sneaking, or monsters
        // started it out of the hero's sight.
        self.roll_surprise(surprise, aware && !surprise);
        self.roll_initiative();
        self.fire(crate::events::GameEvent::CombatStart, super::Source::Map);
        // (And the fighters' own triggers: a boss's words when its fight starts.)
        let uids: Vec<u32> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().filter_map(|f| f.who.npc()).collect());
        for uid in uids {
            self.fire(crate::events::GameEvent::CombatStart, super::Source::Entity(uid));
        }
        self.begin_turn();
        true
    }

    /// The fighters' Dexterity and keys, and everyone onto the grid (tile centres; the hero never on a pit's or a
    /// ledge's tile).
    fn onto_grid(&mut self, order: &mut [Fighter]) {
        let ts = self.ts();
        for f in order.iter_mut() {
            f.dex = self.who_dex(f.who);
            f.key = self.who_key(f.who);
        }
        self.player_mut().move_target = None;
        self.player_mut().moving = false;
        // (What was clicked before the fight is forgotten: a talk or a walk pending would be carried out after it.)
        self.mouse.order = None;
        // (Never on a pit's or a ledge's tile: walkers can't leave one in a fight. At the bottom of a
        // chasm: on its tile there.)
        let at_bottom = self.in_chasm(Who::HERO);
        let p = feet_spot(if at_bottom { feet_tile(self.player().pos, ts) } else { self.open_tile_near(self.own_side_tile(self.player().pos, false, &[])) }, ts);
        self.player_mut().pos = p;
        let mut taken: Vec<TilePos> = order.iter().map(|f| self.who_tile(f.who)).collect();
        for f in order.iter() {
            if let Some(i) = self.who_index(f.who) {
                // (A big creature: its feet at the bottom middle of its square.)
                let n = rules::space_tiles(self.who_block(f.who).map_or(crate::srd::Size::Medium, |b| b.size));
                let feet = self.own_side_tile(self.loaded.entities[i].body.pos, self.who_flies(f.who), &taken);
                taken.push(feet);
                // (Its feet over a chasm's tile while it stands at the rim: onto the ground beside it.)
                let feet = if self.chasm_at(feet).is_some() && !self.in_chasm(f.who) && !self.who_flies(f.who) { self.open_tile_near(feet) } else { feet };
                let pos = if n > 1 { self.space_feet(rules::space_anchor(feet, n), n) } else { feet_spot(feet, ts) };
                let e = &mut self.loaded.entities[i];
                e.body.move_target = None;
                e.body.moving = false;
                e.body.pos = pos;
                self.occupy(i);
            }
        }
    }

    /// A fight of `order` at its first round (`unnoticed`: the foes that hadn't noticed the party when the hero struck).
    fn fresh_combat(&mut self, mut order: Vec<Fighter>, unnoticed: Vec<u32>) -> Combat {
        // (Autoplay `turn ai player on`: the AI plays the hero's turns too, a test word for measuring fights.)
        for f in order.iter_mut().filter(|f| f.who == Who::HERO) {
            f.ai = self.turns.hero_ai;
        }
        let cursor = feet_tile(self.player().pos, self.ts());
        // (The pointer where it rests now: the cursor follows it only once it moves, from the hero's
        // first turn on as at every later one.)
        Combat { round: 1, begun: false, order, current: 0, turn: Turn::default(), helped: Vec::new(), cursor, aim: Aim::Move, walking: Vec::new(), ai_t: 0.4, log: Vec::new(), fast: self.turns.fast, over: false, shove_push: false, selected: 0, then_attack: None, then_pick_up: None, then_door: None, reach: Default::default(), menu: None, attack_mode: None, reach_key: None, mouse_last: super::input::mouse_pos(), once: Vec::new(), scroll: None, item_cast: None, pending_blow: None, pending_react: None, smite_decided: None, smite_spells: Vec::new(), knocking: false, shot: Vec::new(), ai_wrestled: Vec::new(), opening: self.turns.opening.take(), unnoticed, mastery: Default::default(), stopped: None, long_cast: None, covered: Default::default(), aura_hit: Vec::new(), away: Vec::new() }
    }

    /// Everyone's initiative (SRD 5.2.1, *Initiative*: a Dexterity check, a stat block's own Initiative modifier, the higher
    /// DEX first on a tie): disadvantage
    /// for the surprised and the incapacitated, advantage for the invisible, the hidden and Feral Instinct (both
    /// cancel out); exhaustion takes 2 a level off. The order sorted, the fight log's "Initiative:" lines.
    fn roll_initiative(&mut self) {
        let Some(c) = &self.fight else { return };
        // (Weapon of Warning: its bearer and the allies near it, `FeatureEffect::Warning`.)
        let warners: Vec<(Who, Side, i32)> = c
            .order
            .iter()
            .filter_map(|f| self.who_traits(f.who).and_then(|t| t.riders.iter().find_map(|e| if let crate::classes::FeatureEffect::Warning { feet } = e { Some((f.who, f.side, (*feet / 5) as i32)) } else { None })))
            .collect();
        let warned: Vec<Who> = c.order.iter().filter(|f| warners.iter().any(|(w, s, n)| *s == f.side && self.who_dist(*w, f.who) <= *n)).map(|f| f.who).collect();
        let rolls: Vec<(Who, i32, i32)> = c
            .order
            .iter()
            .map(|f| {
                let list = self.who_conditions(f.who);
                let r = conditions::rules(list);
                let adv = self.who_traits(f.who).is_some_and(|t| t.initiative_advantage) || r.invisible || f.hidden || warned.contains(&f.who);
                let dis = f.surprised || !r.can_act;
                let mode = match (adv, dis) {
                    (true, false) => crate::srd::Mode::Advantage,
                    (false, true) => crate::srd::Mode::Disadvantage,
                    _ => crate::srd::Mode::Normal,
                };
                // (Alert: the proficiency bonus on initiative.)
                let prof = if self.who_traits(f.who).is_some_and(|t| t.initiative_prof) { self.who_prof(f.who) } else { 0 };
                (f.who, initiative_roll(initiative_dice(mode), mode, self.who_initiative(f.who) + prof, r.d20_penalty), prof)
            })
            .collect();
        let mut alert: Vec<String> = rolls.iter().filter(|r| r.2 > 0).map(|(w, _, p)| format!("{}: {} +{p}", self.who_name(*w), crate::lang::tr_ui("Initiative proficiency"))).collect();
        if !warned.is_empty() {
            let names: Vec<String> = warned.iter().map(|w| self.who_name(*w)).collect();
            alert.push(format!("{}: {}", crate::lang::tr_ui("Warned, advantage on Initiative"), names.join(", ")));
        }
        let rolls: Vec<(Who, i32)> = rolls.into_iter().map(|(w, i, _)| (w, i)).collect();
        let Some(c) = &mut self.fight else { return };
        for (who, init) in rolls {
            if let Some(f) = c.fighter_mut(who) {
                f.init = init;
            }
        }
        c.order.sort_by(|a, b| b.init.cmp(&a.init).then(b.dex.cmp(&a.dex)));
        c.current = 0;
        let first: Vec<(Who, i32, bool)> = c.order.iter().map(|f| (f.who, f.init, f.surprised)).collect();
        let names: Vec<String> = first.iter().map(|(w, init, s)| format!("{}{} {init}", self.who_name(*w), if *s { " ~" } else { "" })).collect();
        if let Some(c) = &mut self.fight {
            c.log(crate::lang::tr_ui("Fight! Initiative:").into_owned());
            c.log(names.join(", "));
            for l in alert {
                c.log(l);
            }
        }
        self.regain_rages();
    }

    /// Hostile characters near the player that aren't fighting yet join the fight going on (they
    /// came running, noticed it late): their initiative puts them at the end of the round.
    pub(super) fn join_fight(&mut self, aware: bool) -> bool {
        let ts = self.ts();
        let here = self.player().pos;
        let new: Vec<usize> = (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && e.kind == EntityKind::Character && e.hostile && e.companion.is_none() && e.max_hp > 0 && self.hp_of(e) > 0 && e.body.pos.distance(here) <= JOIN_TILES * ts && !self.fighting(e.uid) && (!aware || self.takes_part(i, false)) && !self.runs_from_fight(i)
            })
            .collect();
        if new.is_empty() {
            return false;
        }
        for i in new {
            let uid = self.loaded.entities[i].uid;
            let who = Who::of(uid);
            let dex = self.who_dex(who);
            let r = conditions::rules(self.who_conditions(who));
            let mode = match (r.invisible, !r.can_act) {
                (true, false) => crate::srd::Mode::Advantage,
                (false, true) => crate::srd::Mode::Disadvantage,
                _ => crate::srd::Mode::Normal,
            };
            let init = initiative_roll(initiative_dice(mode), mode, self.who_initiative(who), r.d20_penalty);
            let key = self.who_key(who);
            let name = self.who_name(who);
            let taken: Vec<TilePos> = self.fighter_tiles(who).into_iter().map(|x| x.2).collect();
            let feet = self.own_side_tile(self.loaded.entities[i].body.pos, self.who_flies(who), &taken);
            let e = &mut self.loaded.entities[i];
            e.body.move_target = None;
            e.body.moving = false;
            e.body.pos = feet_spot(feet, ts);
            self.occupy(i);
            let f = Fighter { key, init, dex, ..new_fighter(who, Side::Enemy, true) };
            if let Some(c) = &mut self.fight {
                c.order.push(f);
                c.log(format!("{name} {} ({init})", crate::lang::tr_ui("joins the fight")));
            }
            self.fire(crate::events::GameEvent::CombatStart, super::Source::Entity(uid));
        }
        true
    }

    /// Whether hostile character `i` takes part in a fight starting now: it knows of the party,
    /// or (`hero_struck`) the hero, striking first, sees it.
    fn takes_part(&self, i: usize, hero_struck: bool) -> bool {
        if self.aware_of_party(i) {
            return true;
        }
        let e = &self.loaded.entities[i];
        let eye = self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0);
        hero_struck && e.body.pos.distance(self.player().pos) <= super::combat::ATTACK_SIGHT * self.ts() && self.line_clear(eye, e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0))
    }

    /// Whether `who` can get at the party from where it stands: it flies, has an attack or an
    /// action with a range, or can walk to a party member, over the gaps it can jump (a chasm too wide for it: no) and through a
    /// shut door it would open or break (`ai_doors.rs`).
    pub(in crate::runtime) fn can_get_at_party(&self, who: Who) -> bool {
        // (Somebody inside it, or it inside somebody: `swallow.rs`.)
        if self.who_flies(who) || self.swallowed(who) || !self.inside_of(who).is_empty() {
            return true;
        }
        if self.who_block(who).is_some_and(|b| b.attacks.iter().any(|a| a.range_ft > 0) || b.actions.iter().any(|a| a.range_ft > 0)) {
            return true;
        }
        let mut party = vec![self.who_tile(Who::HERO)];
        party.extend(self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some() && self.hp_of(e) > 0).map(|e| self.tile_of(e.body.pos)));
        let field = self.way_distances(who, &party, REACH_STEPS);
        let space = self.start_space(who);
        space.iter().any(|t| field.contains_key(t)) || space.iter().any(|t| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| field.contains_key(&(t.0 + d.0, t.1 + d.1)))) || self.door_on_way(who, &party).is_some()
    }

    /// The tile someone whose feet are at `pos` stands on in a fight. A thin wall or a shut door along the side of a tile closes the whole
    /// tile then, while outside fights one stands on what is left of its floor: it is the tile beside it on the same side of that wall
    /// or door, not one of `taken`; without one, and everywhere else, the tile itself.
    fn own_side_tile(&self, pos: Vec2, fly: bool, taken: &[TilePos]) -> TilePos {
        let ts = self.ts();
        let t = feet_tile(pos, ts);
        if !self.closed_for(t, fly) {
            return t;
        }
        let doors: Vec<Rect> = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.loaded.entities[i].solid && self.is_door(i)).map(|i| self.loaded.entities[i].body.rect()).filter(|r| occupancy::Occupancy::covered(*r, ts).any(|p| p == t)).collect();
        if doors.is_empty() && !self.loaded.occupancy.thin(t.0, t.1) {
            return t;
        }
        // (Nothing of a door on the straight way there.)
        let clear = |to: Vec2| !(0..=16).map(|k| pos + (to - pos) * (k as f32 / 16.0)).any(|p| doors.iter().any(|r| r.contains(p)));
        let beside = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].map(|d| (t.0 + d.0, t.1 + d.1));
        let ok = |p: &TilePos| !self.closed_for(*p, fly) && self.chasm_at(*p).is_none() && !taken.contains(p) && !self.loaded.occupancy.step_cut(t, *p) && clear(feet_spot(*p, ts));
        beside.into_iter().filter(ok).min_by(|a, b| feet_spot(*a, ts).distance(pos).total_cmp(&feet_spot(*b, ts).distance(pos))).unwrap_or(t)
    }

    /// The tiles `who` takes in a fight from where it stands ([`Self::own_side_tile`]), also before one has begun.
    pub(super) fn start_space(&self, who: Who) -> Vec<TilePos> {
        let n = self.space_n(who);
        rules::footprint(rules::space_anchor(self.own_side_tile(self.who_pos(who), self.who_flies(who), &[]), n), n)
    }

    /// The nearest tile to `t` a walker can stand on in a fight (not a wall, not a pit or a
    /// ledge's edge): `t` itself when it is one.
    pub(in crate::runtime) fn open_tile_near(&self, t: TilePos) -> TilePos {
        let ok = |p: TilePos| !self.terrain_closed(p);
        if ok(t) {
            return t;
        }
        for r in 1..=4i32 {
            let ring = (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) == r);
            if let Some(p) = ring.map(|(dx, dy)| (t.0 + dx, t.1 + dy)).filter(|p| ok(*p)).min_by_key(|p| (p.0 - t.0).pow(2) + (p.1 - t.1).pow(2)) {
                return p;
            }
        }
        t
    }
}

/// A fighter as it enters a fight: no initiative yet, nothing spent, standing.
pub(in crate::runtime) fn new_fighter(who: Who, side: Side, ai: bool) -> Fighter {
    Fighter { who, key: String::new(), side, init: 0, dex: 0, surprised: false, ai, saves: DeathSaves::default(), down: false, out: false, dodging: false, hidden: false, hide_total: 0, reacted: false, readied: false, readied_spell: None, grappling: None, fx: Default::default(), thrown: Vec::new(), mon: Default::default() }
}

/// The d20s of an initiative roll: a second one only with advantage or disadvantage.
pub(super) fn initiative_dice(mode: crate::srd::Mode) -> (i32, i32) {
    let first = crate::srd::dice::die(20) as i32;
    (first, if mode == crate::srd::Mode::Normal { first } else { crate::srd::dice::die(20) as i32 })
}

/// An initiative roll (SRD 5.2.1, *Initiative*: a Dexterity check): the two d20s `dice` (the second counts only with
/// advantage or disadvantage), the DEX modifier, what exhaustion takes off.
pub(in crate::runtime) fn initiative_roll(dice: (i32, i32), mode: crate::srd::Mode, dex: i32, penalty: i32) -> i32 {
    let d = match mode {
        crate::srd::Mode::Normal => dice.0,
        crate::srd::Mode::Advantage => dice.0.max(dice.1),
        crate::srd::Mode::Disadvantage => dice.0.min(dice.1),
    };
    d + dex - penalty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initiative_rolls_by_the_srd_521() {
        use crate::srd::Mode;
        assert_eq!(initiative_roll((15, 4), Mode::Normal, 2, 0), 17);
        assert_eq!(initiative_roll((15, 4), Mode::Disadvantage, 2, 0), 6, "surprised or incapacitated");
        assert_eq!(initiative_roll((4, 15), Mode::Advantage, 2, 0), 17, "invisible or hidden");
        assert_eq!(initiative_roll((15, 4), Mode::Normal, 2, 4), 13, "exhaustion 2");
    }
}
