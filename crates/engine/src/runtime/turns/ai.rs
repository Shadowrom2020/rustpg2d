//! The turns of enemies and of allies left to the AI: pick a foe, walk into reach (melee) or keep
//! a shot (ranged), attack, flee when badly hurt, drink a potion when critical. One step per
//! call, at a readable pace ([`super::Combat::ai_t`]).

use super::{AttackSpec, Aim, Side, Who};
use crate::grid::TilePos;
use crate::runtime::Game;
use crate::srd::combat::Cover;
use crate::srd::conditions;

/// At so many hit points or fewer a burning creature the AI plays puts the fire out before it does anything else.
const FIRE_FEARED: i32 = 8;

fn dist(a: TilePos, b: TilePos) -> i32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) as i32
}

impl Game {
    /// The living foes of `who` that can be attacked (not at 0 HP unless the attacker focuses).
    pub(super) fn ai_foes(&self, who: Who, side: Side) -> Vec<Who> {
        let Some(c) = &self.fight else { return Vec::new() };
        // (Out of the world, or in a shape that can't attack: nobody to fight; nor one that is out of it.)
        if conditions::buffs(self.who_conditions(who)).any(|b| *b == conditions::Buff::Apart) || self.harmless(who) {
            return Vec::new();
        }
        // (A hidden hero is found by blindsight or tremorsense in range.)
        let mut foes: Vec<Who> = c.order.iter().filter(|f| f.side != side && !f.out && !(f.hidden && side == Side::Enemy && !self.perceives(who, f.who))).map(|f| f.who).collect();
        // (One Calm Emotions keeps out of the fight is left alone while there are others.)
        // (Inside a creature: that one alone.)
        foes.retain(|w| !self.parted(who, *w));
        if foes.iter().any(|w| !self.indifferent(*w)) {
            foes.retain(|w| !self.indifferent(*w));
        }
        foes
    }

    /// Whether `who` runs (morale): frightened, or hurt below its *flee below* share.
    fn ai_flees(&self, who: Who) -> bool {
        let Some(i) = self.who_index(who).filter(|_| !self.swallowed(who)) else { return false };
        let e = &self.loaded.entities[i];
        if conditions::rules(self.effects_of(e)).frightened {
            return true;
        }
        let flee_below = match e.behavior {
            crate::defs::Behavior::Chase { flee_below, .. } => flee_below,
            _ => 0.0,
        };
        e.companion.is_none() && e.max_hp > 0 && flee_below > 0.0 && (self.hp_of(e) as f32) < flee_below * e.max_hp as f32
    }

    /// One who runs (`nerve.rs`): Disengage with a foe beside it, else Dash; to the nearest way out, and there it is gone. False:
    /// no way out, or cornered with nowhere nearer to it (it fights then).
    fn ai_runs_off(&mut self, who: Who, side: Side) -> bool {
        if !conditions::can_act(self.who_conditions(who)) || self.swallowed(who) {
            return false;
        }
        let gone = |g: &mut Self| {
            g.leaves_fight(who);
            if let Some(i) = g.who_index(who) {
                g.leaves_map(i);
            }
            g.check_over();
            g.next_turn();
        };
        let reach = self.reachable(who);
        let Some((goal, there)) = self.escape_way(who, &reach) else {
            // (Its walk done, nothing more to do; before it, cornered.)
            let walked = self.fight.as_ref().is_some_and(|c| c.turn.ai_walked);
            if walked {
                self.next_turn();
            }
            return walked;
        };
        if there {
            gone(self);
            return true;
        }
        let Some(turn) = self.fight.as_ref().map(|c| c.turn.clone()) else { return true };
        if turn.ai_walked {
            self.next_turn();
            return true;
        }
        let pressed = !turn.disengaged && self.ai_foes(who, side).iter().any(|f| self.who_dist(who, *f) <= 1 && conditions::can_act(self.who_conditions(*f)));
        // (Cunning Action: the bonus action too, away from whoever is beside it first.)
        if self.ai_bonus_basic(who, if pressed { "disengage" } else { "dash" }) {
            return true;
        }
        if !turn.action {
            let speed = self.who_speed_now(who);
            let Some(c) = self.fight.as_mut() else { return true };
            c.turn.action = true;
            if pressed {
                c.turn.disengaged = true;
            } else {
                c.turn.dash(speed);
            }
            let name = self.who_name(who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui(if pressed { "disengages" } else { "flees" })));
            return true;
        }
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
        }
        let here = self.who_tile(who);
        let path = Self::path_to(&reach, here, goal);
        self.walk(path);
        true
    }

    /// One step of an AI turn: attack, walk, act, or end the turn.
    pub(super) fn ai_step(&mut self) {
        let Some(c) = &self.fight else { return };
        let me = c.current().clone();
        let turn = c.turn.clone();
        let here = self.who_tile(me.who);
        // On fire and with few hit points left: the fire first.
        if !turn.action && conditions::burning(self.who_conditions(me.who)) && self.who_hp(me.who).0 <= FIRE_FEARED {
            self.puts_out_fire(me.who);
            return;
        }
        // (Calm Emotions: its foes are none of its business.)
        if self.indifferent(me.who) {
            let name = self.who_name(me.who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("indifferent, does nothing")));
            self.next_turn();
            return;
        }
        // Someone who would rather run (`CharacterDef::nerve`): for the nearest way off the map.
        if self.who_index(me.who).is_some_and(|i| self.runs(i)) && self.ai_runs_off(me.who, me.side) {
            return;
        }
        // Running away: Dash once, as far from the foes as it gets.
        if self.ai_flees(me.who) {
            // (Abjure Foes: only one of them, so it moves.)
            let one = conditions::buffs(self.who_conditions(me.who)).any(|b| matches!(b, conditions::Buff::OneThing));
            let pressed = !turn.disengaged && self.ai_foes(me.who, me.side).iter().any(|f| self.who_dist(me.who, *f) <= 1 && conditions::can_act(self.who_conditions(*f)));
            if !one && !turn.ai_walked && self.ai_bonus_basic(me.who, if pressed { "disengage" } else { "dash" }) {
                return;
            }
            if !turn.action && !one {
                let speed = self.who_speed_now(me.who);
                let Some(c) = self.fight.as_mut() else { return };
                c.turn.action = true;
                c.turn.dash(speed);
                let name = self.who_name(me.who);
                self.fight_log(format!("{name}: {}", crate::lang::tr_ui("flees")));
            }
            if self.fight.as_ref().is_some_and(|c| !c.turn.ai_walked) {
                let foes: Vec<TilePos> = self.ai_foes(me.who, me.side).into_iter().map(|w| self.who_tile(w)).collect();
                let reach = self.reachable(me.who);
                let best = reach.keys().copied().max_by_key(|t| (foes.iter().map(|f| dist(*t, *f)).min().unwrap_or(0), -(reach[t].0 as i32)));
                if let Some(goal) = best.filter(|g| *g != here) {
                    let path = Self::path_to(&reach, here, goal);
                    if let Some(c) = &mut self.fight {
                        c.turn.ai_walked = true;
                    }
                    self.walk(path);
                    return;
                }
            }
            // Far enough from everyone: it has left the fight.
            let foes: Vec<TilePos> = self.ai_foes(me.who, me.side).into_iter().map(|w| self.who_tile(w)).collect();
            if foes.iter().all(|f| dist(here, *f) as f32 >= super::FLED_TILES) {
                self.leaves_fight(me.who);
            }
            self.next_turn();
            return;
        }
        // A companion told to stay out of fights (order "passive") only dodges.
        let passive = self.who_index(me.who).is_some_and(|i| crate::runtime::companions::order_in(&self.world, &self.loaded.entities[i]) == crate::state::Order::Passive);
        if passive {
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(me.who)) {
                f.dodging = true;
            }
            self.next_turn();
            return;
        }
        // An ally at 0 HP next to it: a healing potion given (a Bonus Action, SRD 5.2.1 *Potion of
        // Healing*), before its own potion and anything else.
        if let Some(ally) = self.potion_patient(me.who) {
            if self.give_potion(me.who, ally).is_ok() {
                return;
            }
        }
        // Its own healing potion below a third of its hit points (a Bonus Action, SRD 5.2.1 *Potion
        // of Healing*: the potion's magic parts heal too).
        if self.drink_potion_if_low(me.who) {
            return;
        }
        // Else something it carries when critical or against a condition (a Bonus Action, SRD 5.2.1
        // *Using a Potion*).
        if !turn.bonus {
            if let Some(i) = self.who_index(me.who) {
                if self.npc_drink_now(i) {
                    if let Some(c) = &mut self.fight {
                        c.turn.bonus = true;
                    }
                    return;
                }
            }
        }
        // An ally asleep or spellbound that a shake wakes (Sleep, Hypnotic Pattern): done, or walked to.
        if self.ai_shake_step(me.who, me.side) {
            return;
        }
        // An ally down that a spell of its brings back: up to them (Cure Wounds' touch, Spare the Dying).
        if self.ai_rescue_step(me.who, me.side) {
            return;
        }
        // A spell that helps its side or marks a foe: Bless, Sanctuary, Invisibility, Hex.
        if self.ai_boon_step(me.who, me.side) {
            return;
        }
        // Its class's actions, a party member's or a foe's with a class (Rage, Second Wind, Turn Undead, bonus strikes).
        if self.ai_class_step(me.who, me.side) {
            return;
        }
        // A monster's save action (a dragon's breath) when it is charged and catches a foe.
        if self.ai_action_step(me.who, me.side) {
            return;
        }
        // A teleport: away when badly hurt and pressed, toward a foe out of reach.
        if self.ai_hop_step(me.who, me.side) {
            return;
        }
        // Its spells (a class's, a stat block's): a heal, an area, a condition, damage.
        if self.ai_cast_step(me.who, me.side) {
            return;
        }
        let foes = self.ai_foes(me.who, me.side);
        let specs = self.ai_specs(me.who, &foes);
        // Every foe hidden: Search for them.
        let hidden = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.side != me.side && f.hidden && !f.out));
        if foes.is_empty() && hidden && !turn.action {
            let _ = self.take_act(super::actions::TurnAct::Search);
            return;
        }
        // (Whom its bite or kiss can take now, held or charmed: up to them, before any other foe.)
        let (prey, prey_r) = self.ai_prey(me.who, &foes);
        // No attack at all (an unarmed commoner): Help an ally against a foe next to both.
        if specs.is_empty() && !turn.action && prey.is_empty() {
            let side = me.side;
            let helpable = foes.iter().copied().find(|f| {
                self.who_dist(me.who, *f) <= 1 && self.fight.as_ref().is_some_and(|c| c.order.iter().any(|a| a.side == side && a.who != me.who && !a.out && !a.down && self.who_dist(a.who, *f) <= 1))
            });
            if let Some(f) = helpable {
                let _ = self.act_on(&Aim::Help, f);
                return;
            }
        }
        // (One with save actions alone, a vampire's bat: it goes where it can use them. One whose mouth is full, a giant toad: to its
        // foes as ever, for when it has room again.)
        let act_r = if specs.is_empty() { self.ai_action_range(me.who, &foes).max(self.shut_reach(me.who)) } else { 0 };
        if foes.is_empty() || (specs.is_empty() && act_r == 0 && prey.is_empty() && self.who_block(me.who).is_none_or(|b| b.actions.is_empty())) {
            self.next_turn();
            return;
        }
        // A shooter with a foe next to it: Disengage (Nimble Escape: the bonus action) and walk
        // off to shoot from a distance instead of at disadvantage.
        let shooter = !specs.is_empty() && specs.iter().all(|s| s.ranged);
        let pressed = foes.iter().any(|f| self.who_dist(me.who, *f) <= 1 && conditions::can_act(self.who_conditions(*f)));
        if shooter && pressed && !turn.disengaged && !turn.ai_walked && !self.swallowed(me.who) {
            // (Cunning Action, Patient Defense.)
            if self.ai_bonus_basic(me.who, "disengage") {
                return;
            }
            let nimble = self.nimble(me.who) && !turn.bonus;
            if nimble || !turn.action {
                if let Some(c) = &mut self.fight {
                    c.turn.disengaged = true;
                    if nimble {
                        c.turn.bonus = true;
                    } else {
                        c.turn.action = true;
                    }
                }
                let name = self.who_name(me.who);
                self.fight_log(format!("{name}: {}", crate::lang::tr_ui("disengages")));
                return;
            }
        }
        let retreating = shooter && pressed && turn.disengaged && !turn.ai_walked;
        // Held (grappled, a net, a web) with no foe to attack from here: it tries to get free.
        if !turn.action && self.escape_dc(me.who).is_some() && !foes.iter().any(|f| specs.iter().any(|s| self.can_attack(me.who, *f, s).is_ok())) {
            if let Some(c) = &mut self.fight {
                c.turn.action = true;
            }
            self.escape(me.who);
            return;
        }
        // Attack now if a foe is in reach (the one most hurt for multiattackers, else the nearest).
        if turn.attacks_on() && !retreating {
            // (Foes down at 0 HP are left alone, except by those with Multiattack: they focus.)
            let focus = turn.attacks_left > 1 || self.who_block(me.who).is_some_and(|b| b.multiattack > 1);
            let needs_hold = self.ai_needs_hold(me.who);
            let mut options: Vec<(Who, Vec<AttackSpec>, i32)> = Vec::new();
            for f in &foes {
                // Down party members are left alone unless the attacker focuses.
                let down = self.fight.as_ref().and_then(|c| c.fighter(*f)).is_some_and(|x| x.down);
                if down && !focus {
                    continue;
                }
                let d = self.who_dist(me.who, *f);
                let best = self.best_attacks(me.who, *f, &specs, needs_hold);
                if let Some(s) = best.first() {
                    let hp = self.who_hp(*f).0;
                    // (Foes it can see first.)
                    let unseen = if self.can_see(me.who, *f) { 0 } else { 1000 };
                    // (The one it ran at before anyone.)
                    let charged = if self.charges(me.who, *f, s) { -10_000 } else { 0 };
                    options.push((*f, best, charged + unseen + if focus { hp } else { d }));
                }
            }
            // A thrown weapon only when no foe can be reached in melee this turn: walk up and strike.
            if options.iter().any(|o| o.1[0].thrown) && self.melee_reachable(me.who, &specs, &foes, focus) {
                options.retain(|o| !o.1[0].thrown);
            }
            if let Some((target, mut equal, _)) = options.into_iter().min_by_key(|o| o.2) {
                // (As good as each other, a tarrasque's Claw and Tail: the dice choose.)
                let k = if equal.len() > 1 { crate::srd::dice::die(equal.len() as u32) as usize - 1 } else { 0 };
                let spec = equal.swap_remove(k);
                // Instead of the blow: a shove or a grapple when it pays.
                if !spec.ranged && (if turn.multi.is_empty() { turn.attacks_left == 1 } else { !turn.action }) && self.ai_wrestle(me.who, me.side, target) {
                    return;
                }
                // (With a light weapon in the right hand: the off-hand's bonus attack may follow.)
                let light = (!spec.ranged || spec.thrown) && self.hand_light(me.who, false);
                self.make_attack(me.who, target, &spec);
                self.attack_spent(me.who, &spec);
                if let Some(c) = &mut self.fight {
                    c.turn.light |= light;
                }
                // Nimble Escape, Cunning Action: hide after the last attack (the bonus action), where it can.
                if self.fight.as_ref().is_some_and(|c| c.turn.attacks_left == 0 && !c.turn.bonus) && (self.nimble(me.who) || self.bonus_basic(me.who, "hide").is_some()) {
                    self.ai_hide_bonus(me.who, me.side);
                }
                return;
            }
        }
        // Two light weapons: after the Attack action, the bonus attack with the left hand's.
        if !retreating && self.ai_offhand_step(me.who, &foes) {
            return;
        }
        // A foe's wall of ice between it and every foe: through it.
        if !retreating && prey.is_empty() && self.ai_wall_step(me.who, &foes) {
            return;
        }
        // A shut door between it and every foe: opened, or broken down (`ai_doors.rs`).
        if !retreating && prey.is_empty() && self.ai_door_step(me.who, &foes) {
            return;
        }
        let turn = self.fight.as_ref().map_or(turn, |c| c.turn.clone());
        // Walk: to a tile with a foe in reach, else as near the nearest foe as it gets.
        if !turn.ai_walked && turn.moved < turn.speed && (!turn.action || turn.disengaged || turn.unlocked || turn.attacks_on() || !prey.is_empty()) && (!specs.is_empty() || act_r > 0 || !prey.is_empty()) {
            let reach = self.reachable(me.who);
            // (Toward those its attacks harm: with holy water in hand to the undead among them.)
            let harmed = |f: &Who| specs.is_empty() || specs.iter().any(|s| self.harmed_by(*f, s));
            let foes: Vec<Who> = if prey.is_empty() { foes.into_iter().filter(harmed).collect() } else { prey.clone() };
            // (A caster keeps its distance like a shooter, within its spells' range.)
            // (Not one whose Multiattack is made of melee attacks, a dragon with a spell in one's place.)
            let brawls = !turn.multi.is_empty() && specs.iter().any(|s| !s.ranged) && !specs.iter().any(|s| s.ranged && self.attack_named(me.who, s));
            let spell_r = if prey.is_empty() && !brawls { self.ai_spell_range(me.who) } else { 0 };
            let ranged = prey.is_empty() && !specs.is_empty() && (specs.iter().all(|s| s.ranged) || spell_r >= 3);
            // (Every tile of the foes' spaces; from the square a big mover would take.)
            let foe_tiles: Vec<TilePos> = foes.iter().flat_map(|w| self.who_space(*w)).collect();
            let nearest = foes.iter().copied().min_by_key(|w| self.who_dist(me.who, *w));
            let mn = self.space_n(me.who);
            let from_space = |t: TilePos, f: TilePos| crate::srd::combat::space_dist(crate::srd::combat::space_anchor(t, mn), mn, f, 1);
            // (A charge at one of them, where the way is free: a boar's, a gorgon's.)
            if let Some(path) = self.charge_way(me.who, &specs, &foes, &reach).filter(|_| prey.is_empty()) {
                if let Some(c) = &mut self.fight {
                    c.turn.ai_walked = true;
                }
                self.walk(path);
                return;
            }
            let mut best: Option<(i32, TilePos)> = None;
            // Its thrown weapon lying within this turn's walk: take it back first.
            let mine = self.thrown_tiles(me.who).into_iter().filter(|t| reach.contains_key(t)).min_by_key(|t| reach[t].0);
            // Out of reach this turn: the walking distance to the foes (round trees and walls, over the gaps it can jump),
            // not the straight line, so it doesn't walk into a dead end.
            let field = self.way_distances(me.who, &foe_tiles, 48);
            let way = |t: &TilePos| field.get(t).copied().unwrap_or(200);
            // (Not into its own side's harmful auras, nor a foe's, when another way serves as well.)
            let harm = self.aura_costs(me.who, me.side);
            for (t, (cost, _)) in reach.iter() {
                if mine.is_some() {
                    break;
                }
                let near = foe_tiles.iter().map(|f| from_space(*t, *f)).min().unwrap_or(99);
                let score = if ranged {
                    // Shooters: within their range with a line to the nearest foe, not next to a
                    // foe, the shortest walk.
                    let r = specs.iter().map(|s| s.range).max().unwrap_or(1).max(spell_r);
                    let line = nearest.is_some_and(|f| near <= r && self.cover_from(*t, me.who, f) != Cover::Total);
                    if near <= r && near > 1 && line {
                        *cost as i32
                    } else {
                        1000 + (way(t) - r).max(0) * 10 + if line { 0 } else { 50 } + *cost as i32
                    }
                } else {
                    let r = if !prey.is_empty() { prey_r } else if specs.is_empty() { act_r } else { specs.iter().filter(|s| !s.ranged).map(|s| s.reach).max().unwrap_or(1) };
                    // (Within a long reach only past no wall and no shut door; a save action's range asks for none of it.)
                    let meets = |w: &Who| {
                        let (at, sn) = (self.space_anchor(*w), self.space_n(*w));
                        let me = (crate::srd::combat::space_anchor(*t, mn), mn);
                        crate::srd::combat::space_dist(me.0, mn, at, sn) <= r && !self.spaces_walled_off(me, (at, sn))
                    };
                    if near <= r && (near <= 1 || (specs.is_empty() && prey.is_empty()) || foes.iter().any(meets)) {
                        *cost as i32
                    } else {
                        1000 + way(t) * 10 + *cost as i32 / 5
                    }
                };
                let score = score + harm(*t);
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, *t));
                }
            }
            drop(harm);
            if let Some(t) = mine {
                best = Some((0, t));
            }
            if let Some(c) = &mut self.fight {
                c.turn.ai_walked = true;
            }
            if let Some((_, goal)) = best.filter(|b| b.1 != here) {
                let path = Self::path_to(&reach, here, goal);
                if !path.is_empty() {
                    self.walk(path);
                    return;
                }
            }
        }
        // Nobody in reach though it walked: a Dash with the bonus action (Cunning Action, Step of the Wind), and on.
        if turn.ai_walked && turn.attacks_on() && !turn.attacked && !specs.is_empty() && self.who_speed_now(me.who) > 0 && self.ai_bonus_basic(me.who, "dash") {
            if let Some(c) = &mut self.fight {
                c.turn.ai_walked = false;
            }
            return;
        }
        // The bonus action still left: thieves' tools (Fast Hands).
        if self.ai_tools_step(me.who, me.side) {
            return;
        }
        // Nothing in reach after walking: Dodge (the action) rather than nothing.
        if !turn.action && (turn.ai_walked || specs.is_empty()) {
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(me.who)) {
                f.dodging = true;
            }
        }
        self.next_turn();
    }

    /// The bonus attack with the weapon in the left hand (two-weapon fighting), once `who` took
    /// the Attack action with light weapons in both hands: a foe in reach (the most hurt), else
    /// a throw at the nearest one it can hit (a thrown light weapon). Whether it attacked.
    pub(super) fn ai_offhand_step(&mut self, who: Who, foes: &[Who]) -> bool {
        if self.act_ready(super::actions::TurnAct::OffHand).is_err() {
            return false;
        }
        let specs = self.offhand_specs(who);
        let up = |g: &Game, f: Who| !g.fight.as_ref().and_then(|c| c.fighter(f)).is_some_and(|x| x.down);
        let hits = |g: &Game, f: Who, ranged: bool| specs.iter().any(|s| s.ranged == ranged && g.harmed_by(f, s) && g.can_attack(who, f, s).is_ok());
        let strike = foes.iter().copied().filter(|f| up(self, *f) && hits(self, *f, false)).min_by_key(|f| self.who_hp(*f).0);
        let throw = || foes.iter().copied().filter(|f| up(self, *f) && hits(self, *f, true)).min_by_key(|f| self.who_dist(who, *f));
        let Some(target) = strike.or_else(throw) else { return false };
        self.act_on(&Aim::OffHand, target).is_ok()
    }

    /// Whether `who` can still walk next to one of `foes` this turn and strike it with a melee
    /// attack of `specs` (foes down at 0 HP count only when it `focus`es on them).
    pub(super) fn melee_reachable(&self, who: Who, specs: &[AttackSpec], foes: &[Who], focus: bool) -> bool {
        let Some(reach) = specs.iter().filter(|s| !s.ranged).map(|s| s.reach).max() else { return false };
        if self.fight.as_ref().is_none_or(|c| c.turn.ai_walked) {
            return false;
        }
        let spaces: Vec<(TilePos, i32)> = foes.iter().filter(|f| focus || !self.fight.as_ref().and_then(|c| c.fighter(**f)).is_some_and(|x| x.down)).map(|f| (self.space_anchor(*f), self.space_n(*f))).collect();
        let mn = self.space_n(who);
        let meets = |a: TilePos, f: &(TilePos, i32)| crate::srd::combat::space_dist(a, mn, f.0, f.1) <= reach && !self.spaces_walled_off((a, mn), *f);
        self.reachable(who).keys().any(|t| spaces.iter().any(|f| meets(crate::srd::combat::space_anchor(*t, mn), f)))
    }

    /// Speed (feet) for Dash: the creature's speed.
    pub(super) fn who_speed_now(&self, who: Who) -> u32 {
        self.who_speed(who)
    }

    /// A fleeing enemy got away: out of this fight (it walks home later).
    pub(super) fn leaves_fight(&mut self, who: Who) {
        let name = self.who_name(who);
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.out = true;
        }
        self.fight_log(format!("{name} {}", crate::lang::tr_ui("got away")));
        // (A road encounter's: gone from its place too, the way is clear without it.)
        self.road_foe_gone(who);
    }

    /// A member who leaves the party in a fight (`leave_party`) leaves the fight too: its uid is a member's and names
    /// nobody afterwards, so a turn of its own would never end.
    pub(in crate::runtime) fn sent_from_fight(&mut self, who: Who) {
        let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)).filter(|f| !f.out) else { return };
        f.out = true;
        let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui("stops fighting"));
        self.fight_log(line);
        self.check_over();
        if self.fight.as_ref().is_some_and(|c| !c.over && c.current().who == who) {
            self.next_turn();
        }
    }

    pub(in crate::runtime) fn fight_log(&mut self, line: String) {
        if let Some(c) = &mut self.fight {
            c.log(line);
        }
    }
}
