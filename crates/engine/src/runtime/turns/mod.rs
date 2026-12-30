//! Turn-based combat (the SRD's): a fight starts where hostiles notice the party or the hero
//! attacks, everyone near rolls initiative and acts in turns on the tile grid (5 ft a tile):
//! movement up to the speed, one action, one bonus action, one reaction a round. Attacks roll
//! against armor class ([`crate::srd::combat`]), creatures at 0 HP die, the hero and party
//! members fall unconscious and make death saving throws. Exploration (free movement) resumes
//! when no enemy is left. `ai.rs` plays the characters' turns, `ui.rs` draws the bars, overlays
//! and the log and reads the player's input.

mod actions;
mod ai;
mod ai_cast;
mod ai_doors;
mod asked;
mod attack;
mod auras;
mod begin;
pub(in crate::runtime) mod casting;
mod command;
mod doors;
mod downed;
mod dying;
mod ending;
mod eyes;
mod features;
mod mastery;
mod monster_actions;
mod multi;
mod orders;
mod reactions;
mod said;
mod swallow;
pub(in crate::runtime) mod menu;
mod throwing;
mod ui;
pub(in crate::runtime) mod vision;
mod walking;

pub(super) use actions::TurnAct;
pub(super) use attack::*;
pub(super) use begin::*;
pub(super) use casting::CastAt;
pub(super) use doors::NO_WITS;
pub(super) use said::{Said, Taken};
pub(super) use walking::*;

use gfx::prelude::*;

use super::combat::ShotLook;
use super::juice::NumberKind;
use super::shown::Show;
use super::who::Who;
use super::{combat, input, occupancy, Game, Mover, Source};
use crate::entity::{EntityKind, Facing};
use crate::grid::{feet_spot, feet_tile, TilePos};
use crate::srd::combat::{self as rules, AttackSituation, Cover, DeathOutcome, DeathSaves};
use crate::srd::conditions::{self, Condition, ConditionSpec};
use crate::srd::{Ability, DamageType, Mode};

/// The turns beside the fight itself (`Game::fight`): what begins one, how the AI plays, and the rounds as the world's
/// clock.
#[derive(Default)]
pub(in crate::runtime) struct Turns {
    /// The move that is starting a fight (an attack, a combat spell), its target and who makes it (the hero, or a
    /// party member who acts, 0.44): it waits, aimed, for that one's first turn (`turns::Combat::opening`).
    pub(in crate::runtime) opening: Option<(Aim, Option<u32>, super::who::Who)>,
    /// The AI's turns without pauses (autoplay `turn fast`).
    pub(in crate::runtime) fast: bool,
    /// The AI plays the hero's turns too (autoplay `turn ai player on`: a test word for measuring fights, not saved).
    pub(in crate::runtime) hero_ai: bool,
    /// The world's time in a fight: rounds of six seconds (`srd::combat::RoundClock`).
    pub(in crate::runtime) clock: crate::srd::combat::RoundClock,
    /// Who of the party lies at 0 HP outside a fight ([`Game::falls_outside_fight`]).
    pub(in crate::runtime) dying: Vec<dying::Dying>,
    /// A member is walked alone because the hero is dying: the whole party walks again when they are up.
    pub(in crate::runtime) handed_on: bool,
    /// Whose eyes the screen shows ([`Game::eyes`]).
    pub(in crate::runtime) eyes: eyes::Eyes,
}

/// How far (tiles) from where it starts a fight draws everyone in.
pub(super) const JOIN_TILES: f32 = 12.0;
/// A fleeing enemy this far (tiles) from every foe has left the fight.
pub(super) const FLED_TILES: f32 = 15.0;
/// How far (steps) a foe's way to the party is looked for when deciding whether it can get at it.
const REACH_STEPS: i32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Party,
    Enemy,
}

/// One combatant in the turn order.
#[derive(Clone, Debug)]
pub(super) struct Fighter {
    pub who: Who,
    /// Its name ("player", a character's name or definition id), kept for when it is gone.
    pub key: String,
    pub side: Side,
    pub init: i32,
    pub dex: i32,
    /// Skips its first turn (round 1).
    pub surprised: bool,
    /// Its turns are played by the AI (enemies, allies, party members left to it).
    pub ai: bool,
    /// The hero and party members at 0 HP.
    pub saves: DeathSaves,
    pub down: bool,
    /// Out of the fight (dead, fled).
    pub out: bool,
    /// Took the Dodge action (until its next turn).
    pub dodging: bool,
    /// Can't be seen (Hide, until it attacks or casts a spell with words, or a foe finds it).
    pub hidden: bool,
    /// Its Stealth total when it hid: the DC to find it with Perception (SRD 5.2.1, *Hide*).
    pub hide_total: i32,
    /// Its reaction is spent until its next turn.
    pub reacted: bool,
    /// Readied an attack (Ready): the next foe entering its reach.
    pub readied: bool,
    /// A readied spell (its id and slot, paid): cast at the first foe that comes within its
    /// range, while its concentration holds.
    pub readied_spell: Option<(String, u32, usize)>,
    /// Who it is grappling.
    pub grappling: Option<Who>,
    /// What its class features keep going (rage, inspiration, temporary hit points…).
    pub fx: features::ClassFx,
    /// The weapons it threw and hasn't picked up again.
    pub thrown: Vec<throwing::Thrown>,
    /// A monster's recharge, uses, legendary points, regeneration (`monster_actions.rs`).
    pub mon: monster_actions::MonsterFx,
}

/// What the player-controlled turn's cursor does on Confirm.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Aim {
    /// Walk to a reachable tile (an enemy in reach is attacked).
    Move,
    Attack,
    /// Two-weapon fighting: the off-hand's attack (a bonus action).
    OffHand,
    Help,
    Grapple,
    Shove,
    /// A spell at a slot level (0 = a cantrip).
    Cast(String, u32),
    /// A class action (its id).
    Feature(String),
}

/// The current turn's economy.
#[derive(Clone, Debug, Default)]
pub(super) struct Turn {
    /// Feet moved and the speed (doubled by Dash).
    pub moved: u32,
    pub speed: u32,
    /// The feet of `moved` that standing up cost: no moving from the place (Steady Aim).
    pub stood: u32,
    /// Steady Aim: its next attack roll this turn has advantage.
    pub steady: bool,
    /// Steady Aim was used: the speed is 0 until the turn ends, whatever would add to it.
    pub rooted: bool,
    pub action: bool,
    pub bonus: bool,
    pub disengaged: bool,
    /// Attacks left of the Attack action (Multiattack).
    pub attacks_left: u32,
    /// The parts left of a Multiattack that names them (`StatBlock::multiattack_of`); empty: any attack, `attacks_left` times.
    pub multi: Vec<crate::srd::MultiPart>,
    /// Its Attack action is under way: what is left of it may be used though the action is taken.
    pub begun: bool,
    /// It took the Attack action (the off-hand's bonus attack may follow).
    pub attacked: bool,
    /// An attack of its Attack action was made with a light weapon in the right hand (the
    /// off-hand's bonus attack may follow, also when that one was thrown).
    pub light: bool,
    /// The AI walked already this turn.
    pub ai_walked: bool,
    /// The AI teleported already this turn (`Game::ai_hop_step`).
    pub hopped: bool,
    /// The free object interaction is used (drawing or stowing a weapon, opening or shutting a door): the next takes the
    /// action ([`Turn::uses_object`]).
    pub interacted: bool,
    /// Its action went into unlocking a door: the AI walks on all the same.
    pub unlocked: bool,
    /// A spell slot was spent on this turn (SRD 5.2.1: one spell with a spell slot a turn).
    pub slot_spent: bool,
    /// The spells whose creature dropped to 0 hit points on this turn (their effects' source): they go over to a new one on a later
    /// turn (`SpellPart::Again`'s `when_down`: Hex).
    pub fell: Vec<String>,
    /// The tiles walked one after the other since its last attack roll, the one it set out from first: a charge
    /// ([`Game::run_ft`]).
    pub run: Vec<TilePos>,
    /// It walks as a Command told it: the turn is over when it gets there.
    pub told: bool,
}

pub(super) struct Combat {
    pub round: u32,
    /// A turn of the current round has begun: the round counts on the clock when the fight
    /// ends in it (`Game::round_passed`).
    pub begun: bool,
    pub order: Vec<Fighter>,
    /// Index into `order`.
    pub current: usize,
    pub turn: Turn,
    /// An ally helped against this target (the next attack against it has advantage).
    pub helped: Vec<Who>,
    pub cursor: TilePos,
    pub aim: Aim,
    /// A walk on screen: the tiles left, and the seconds to the next one.
    pub walking: Vec<TilePos>,
    /// Seconds before the AI's next step (its pace).
    pub ai_t: f32,
    /// Readable lines of what happened (the newest last).
    pub log: Vec<String>,
    /// The AI acts without pausing (autoplay `turn fast`).
    pub fast: bool,
    /// The fight is decided: ends after the current animation.
    pub over: bool,
    /// Shove pushes a tile away instead of knocking prone.
    pub shove_push: bool,
    /// The action bar's selected entry (the keys).
    pub selected: usize,
    /// An attack to make once the walk there ends (a click on a foe out of reach).
    pub then_attack: Option<Who>,
    /// Items to pick up once the walk next to them ends (a right-click on a pile out of reach).
    pub then_pick_up: Option<TilePos>,
    /// The door (its uid) to open or shut once the walk next to it ends (a click on one out of reach).
    pub then_door: Option<u32>,
    /// The current fighter's reachable tiles (the overlay, clicks), and what they were for.
    pub reach: Reach,
    /// The choice window over the action bar (Cast, Class, Attack: strike or throw).
    pub menu: Option<menu::FightMenu>,
    /// How the aimed Attack uses a weapon that can be thrown too: Some(true) = throw it,
    /// Some(false) or None = strike.
    pub attack_mode: Option<bool>,
    pub reach_key: Option<(usize, u32, u32, u32, TilePos, usize, u64)>,
    /// The mouse's last screen position (the cursor follows it when it moves).
    pub mouse_last: Vec2,
    /// Once-per-turn features used in the current turn (Sneak Attack…), by whom.
    pub once: Vec<(Who, &'static str)>,
    /// A scroll being read: its spell is aimed (used up when cast).
    pub scroll: Option<String>,
    /// A spell cast from an item being aimed (its charges are spent when cast).
    pub item_cast: Option<crate::runtime::magic_items::ItemCast>,
    /// A finishing blow waiting for the player's Kill / Knock out.
    pub pending_blow: Option<PendingBlow>,
    /// An attack held for the hero's reaction (the Reaction window).
    pub pending_react: Option<reactions::PendingReact>,
    /// The hero's answer about Divine Smite for the hit being landed.
    pub smite_decided: Option<reactions::ReactChoice>,
    /// The smite spells (`SpellCast::AfterHit`) and slots offered for the hit being landed (slot 0:
    /// without a slot, Paladin's Smite); `ReactChoice::SmiteSpell(k)` is the `k`th.
    pub smite_spells: Vec<(String, u32)>,
    /// The damage being dealt knocks out instead of killing.
    pub knocking: bool,
    /// The hero's ammunition shot in this fight (item, count): half is found again after it.
    pub shot: Vec<(String, u32)>,
    /// The AI shoved or grappled these (target, round): once per target and round.
    pub ai_wrestled: Vec<(Who, u32)>,
    /// The move the hero started the fight with and its target: aimed when the hero's first
    /// turn comes (the SRD's initiative decides when that is).
    pub opening: Option<(Aim, Option<u32>, Who)>,
    /// The enemies that hadn't noticed the hero when the hero started the fight (uids).
    pub unnoticed: Vec<u32>,
    /// The marks of weapon masteries (Sap, Slow, Vex) until they lapse.
    pub mastery: mastery::MasteryFx,
    /// Time stopped (`SpellPart::ExtraTurns`: Time Stop): whose it is and the turns in a row it has left.
    pub stopped: Option<(Who, u32)>,
    /// The spell of a minute or more the hero opened the fight with from the action bar (Tsunami): cast on the
    /// hero's first turn, before the foes act, as the casting began before they noticed. Gone after that turn.
    pub long_cast: Option<String>,
    /// The tiles a creature's save action (a breath) or a spell of the AI's has just covered, drawn for the seconds left: what
    /// a line or a cone caught is seen.
    pub covered: (Vec<TilePos>, f32),
    /// Whom which aura (its creature and its name) has acted on this turn: once a turn (`auras.rs`).
    pub aura_hit: Vec<(Who, String, Who)>,
    /// Who was out of the world when last looked (`Buff::Apart`: `back_in_the_world`).
    pub away: Vec<Who>,
}

/// How long the tiles of a breath stay marked (seconds).
pub(super) const COVERED: f32 = 1.4;

/// What a fight log keeps.
const LOG_LEN: usize = 40;

impl Turn {
    /// The speed grows by `feet` (Dash); not while Steady Aim holds it at 0.
    pub fn dash(&mut self, feet: u32) {
        if !self.rooted {
            self.speed += feet;
        }
    }
}

impl Combat {
    pub(super) fn current(&self) -> &Fighter {
        &self.order[self.current]
    }

    pub(in crate::runtime) fn fighter(&self, who: Who) -> Option<&Fighter> {
        self.order.iter().find(|f| f.who == who)
    }

    pub(in crate::runtime) fn fighter_mut(&mut self, who: Who) -> Option<&mut Fighter> {
        self.order.iter_mut().find(|f| f.who == who)
    }

    pub(super) fn log(&mut self, line: String) {
        self.log.push(line);
        let extra = self.log.len().saturating_sub(LOG_LEN);
        self.log.drain(..extra);
    }
}

impl Game {
    /// The project has combat (the player character has HP).
    pub(super) fn combat_on(&self) -> bool {
        self.fight.is_some() || self.combat_enabled()
    }

    fn combat_enabled(&self) -> bool {
        self.player_max_hp() > 0
    }

    // ------------------------------------------------------------------------------ turns

    /// The current fighter's turn starts: its economy, conditions per round, death saves.
    fn begin_turn(&mut self) {
        let Some(c) = &mut self.fight else { return };
        c.begun = true;
        let f = c.current().clone();
        c.turn = Turn { attacks_left: 1, ..Default::default() };
        c.aim = Aim::Move;
        (c.menu, c.attack_mode) = (None, None);
        c.helped.retain(|w| *w != f.who);
        let mut held = None;
        if let Some(me) = c.fighter_mut(f.who) {
            me.dodging = false;
            me.reacted = false;
            me.readied = false;
            held = me.readied_spell.take();
        }
        // A readied spell that didn't go off is lost (with its slot), and its concentration.
        if let Some((id, ..)) = held {
            if self.concentration_of(f.who).as_deref() == Some(&format!("ready:{id}")) {
                self.end_concentration(f.who);
            }
        }
        // (Before this turn takes a stun away: the concentration it broke is over.)
        self.drop_concentration_when_incapacitated();
        // (Its Banishment has lasted its whole minute: those of other planes don't come back, before what holds them ends.)
        if self.concentration_mut(f.who).is_some_and(|(_, t)| *t <= conditions::ROUND) {
            if let Some(source) = self.concentration_of(f.who) {
                self.never_come_back(&source);
            }
            if self.fight.is_none() {
                return;
            }
        }
        // (The rounds of what it gave, on whoever has it, also when it is dead: a spell, a stun, a poison last their time.)
        self.rounds_run(f.who, false);
        if f.out {
            self.tick_shapes(conditions::ROUND, Some(f.who));
            self.tick_areas(conditions::ROUND, Some(f.who));
            self.next_turn();
            return;
        }
        // (The Sap and Slow it gave lapse.)
        self.drop_unheld();
        self.mastery_turn_start(f.who);
        self.class_turn_start(f.who);
        // (A monster's recharge, legendary points, regeneration.)
        self.monster_turn_start(f.who);
        self.damage_on_own_turn(f.who);
        // (Those inside a creature where it is now, and what its inside does to them.)
        self.settle_inside();
        self.settle_vanished();
        self.inside_hurts(f.who, false);
        if self.fight.is_none() {
            return;
        }
        // (Concentration's time: a round of the caster's.)
        if let Some((_, t)) = self.concentration_mut(f.who) {
            *t -= conditions::ROUND;
            if *t <= 0.0 {
                self.concentration_lasted(f.who);
            }
        }
        // (Its target made its save, or fell, since: free to concentrate on another spell this turn.)
        self.drop_idle_concentration();
        self.back_in_the_world();
        // (Shapes, summons and lasting areas: a round of their caster's; those it starts in act on it.)
        self.tick_shapes(conditions::ROUND, Some(f.who));
        self.areas_new_turn();
        if let Some(c) = &mut self.fight {
            c.aura_hit.clear();
        }
        self.tick_areas(conditions::ROUND, Some(f.who));
        // (Tsunami: the caster's moving walls go on.)
        self.areas_move(f.who);
        self.whirl_moves(f.who);
        self.areas_turn(f.who);
        self.auras_turn_start(f.who);
        self.douse_fires();
        // (SRD 5.2.1: the surprised lose no turn: surprise was their initiative's disadvantage.)
        // Conditions run a round: damage and healing per round fall now.
        // (What somebody in the fight gave counts its rounds on that one's turns, `rounds_run`.)
        let others: Vec<(String, String)> = self.who_conditions(f.who).iter().filter(|a| self.counter_in_fight(a).is_some()).map(|a| (a.source.clone(), a.turns_of.clone())).collect();
        let ticks = self.who_conditions_mut(f.who).map(|l| conditions::tick_where(l, conditions::ROUND, |a| !others.iter().any(|(s, t)| *s == a.source && *t == a.turns_of))).unwrap_or_default();
        self.tick_coating(f.who, conditions::ROUND);
        for (amount, t) in ticks {
            match t {
                Some(t) => self.blamed(self.ongoing_giver(f.who, t), |g| g.combat_damage(f.who, amount, Some(t), false, None)),
                None => self.combat_heal(f.who, amount),
            }
        }
        self.rain_on(f.who);
        // (Searing Smite: its burning, then the save that ends it.)
        if self.fight.as_ref().and_then(|c| c.fighter(f.who)).is_some_and(|x| !x.out && !x.down) {
            self.repeat_starts(f.who);
        }
        // (Lava at the bottom of a chasm: its fire, `chasms.rs`.)
        if self.fight.as_ref().and_then(|c| c.fighter(f.who)).is_some_and(|x| !x.out && !x.down) {
            self.chasm_turn_burns(f.who);
        }
        if self.fight.is_none() {
            return;
        }
        let Some(c) = &self.fight else { return };
        let me = c.fighter(f.who).cloned().unwrap_or(f);
        if me.out {
            self.next_turn();
            return;
        }
        if me.down {
            self.death_save(me.who);
            self.next_turn();
            return;
        }
        // A grapple ends when the grappler isn't next to its target any more (a spell's hand holds it wherever its caster is).
        let grappled = self.who_conditions(me.who).iter().any(|a| a.condition == Some(Condition::Grappled) && !conditions::is_spell(&a.source));
        if grappled {
            let held = self.fight.as_ref().is_some_and(|c| c.order.iter().any(|g| (g.grappling == Some(me.who) || (self.holds_at_once(g.who) > 1 && self.held_by(g.who).contains(&me.who))) && !g.out && !g.down && conditions::can_act(self.who_conditions(g.who)) && self.who_dist(g.who, me.who) <= self.grapple_reach(g.who)));
            if !held {
                if let Some(l) = self.who_conditions_mut(me.who) {
                    conditions::end_grapple(l);
                }
            }
        }
        // (A hider whose Stealth total its passive Perception reaches is found: SRD 5.2.1, *Hide*.)
        self.find_hidden_passively(me.who);
        let speed = self.who_speed(me.who);
        // (Extra Attack: the hero's class; Multiattack, a party member's Extra Attack: the block.)
        let (multi, parts) = (self.multiattack_of(me.who), self.multi_parts(me.who));
        let act = conditions::can_act(self.who_conditions(me.who));
        let Some(c) = self.fight.as_mut() else { return };
        c.turn.speed = speed;
        c.turn.attack_anew(multi, parts);
        c.ai_t = if c.fast { 0.0 } else { 0.35 };
        if !act {
            let line = format!("{} {}", self.who_name(me.who), crate::lang::tr_ui("can't act"));
            self.fight_log(line);
            // (Turned undead, one a harpy's song draws: incapacitated, it walks all the same.)
            if speed > 0 {
                self.compelled_turn(me.who);
            }
            // (Incapacitated but able to move, a stunned one (SRD 5.2.1): a fighter the player plays may still walk;
            // no action, bonus action or reaction. The AI's stay where they are.)
            if speed > 0 && !me.ai {
                if let Some(c) = self.fight.as_mut() {
                    (c.turn.action, c.turn.bonus, c.turn.attacks_left) = (true, true, 0);
                    if let Some(f) = c.fighter_mut(me.who) {
                        f.reacted = true;
                    }
                }
                return;
            }
            self.next_turn();
            return;
        }
        // (Command: what it was told needs no standing up.)
        if self.commanded_at_once(me.who) {
            return;
        }
        // Standing up from prone costs half the speed: the standing one's (the speed above was a crawler's, halved).
        if conditions::has(self.who_conditions(me.who), Condition::Prone) {
            if let Some(l) = self.who_conditions_mut(me.who) {
                conditions::remove(l, Condition::Prone);
            }
            let speed = self.who_speed(me.who);
            let Some(c) = self.fight.as_mut() else { return };
            c.turn.speed = speed;
            (c.turn.moved, c.turn.stood) = (speed / 2, speed / 2);
        }
        // (At the bottom of a chasm: the climb out, its movement; `chasms.rs`.)
        self.chasm_turn(me.who, me.ai);
        // (Compulsion, Irresistible Dance: its movement goes first, as the spell wants.)
        self.compelled_turn(me.who);
        // (Confusion: its d10.)
        self.confused_turn(me.who);
        // (Bestow Curse: a save, or it only dodges. Command: the walk it was told.)
        self.falters(me.who);
        self.commanded_walk(me.who);
        let cursor = feet_tile(self.who_pos(me.who), self.ts());
        if let Some(c) = &mut self.fight {
            c.cursor = cursor;
        }
        // The first turn of the one who started the fight (the hero, a member who acts): its move, aimed at its target.
        if self.fight.as_ref().and_then(|c| c.opening.as_ref()).is_some_and(|o| o.2 == me.who) {
            if let Some((aim, target, _)) = self.fight.as_mut().and_then(|c| c.opening.take()) {
                let long = match &aim {
                    Aim::Cast(id, _) => self.project.db.spell(id).filter(|d| matches!(d.casting, crate::skills::SpellCast::Minutes(_))).map(|d| d.id.clone()),
                    _ => None,
                };
                if let Some(c) = &mut self.fight {
                    c.long_cast = long;
                }
                self.aim_opening(aim, target);
            }
        }
    }

    /// Aims the hero's opening move at its target (when it is still in the fight; else at the
    /// nearest foe, as choosing it from the action bar would).
    fn aim_opening(&mut self, aim: Aim, target: Option<u32>) {
        match &aim {
            Aim::Cast(id, slot) => self.aim_spell(id, *slot),
            _ => self.set_aim(aim.clone()),
        }
        let alive = target.map(Who::of).filter(|w| self.fight.as_ref().is_some_and(|c| c.fighter(*w).is_some_and(|f| !f.out && !f.down)));
        if let Some(w) = alive {
            let t = self.who_tile(w);
            if let Some(c) = &mut self.fight {
                c.cursor = t;
            }
        }
    }

    /// A round of the fight is over (or the fight ended in it): six seconds of the world's time
    /// pass. The clock goes on by them, and what hangs on it with it (the hour and the light,
    /// regrowing props, crops, hunger, diseases); the world outside the fight (characters not in
    /// it, timers) plays them out over the next moments (spawners count the clock, holding
    /// back who is due until the fight is over). Durations counted in rounds
    /// (conditions, spells) are counted by the turns themselves.
    pub(in crate::runtime) fn round_passed(&mut self) {
        let hours = self.turns.clock.round_over(&mut self.world);
        self.world.clock.play_clock += crate::srd::conditions::ROUND as f64;
        // (An object has no turn: what burns takes its damage here, once a round.)
        self.burn_objects();
        self.water_crops(hours);
    }

    /// Ends the current turn: the next one in initiative order (a new round after the last).
    pub(super) fn next_turn(&mut self) {
        if let Some(c) = &mut self.fight {
            c.long_cast = None;
        }
        // A finishing blow still waiting for Kill / Knock out lands as a kill.
        if self.fight.as_ref().is_some_and(|c| c.pending_blow.is_some()) {
            if let Some(c) = &mut self.fight {
                c.menu = None;
            }
            self.finish_blow(false);
        }
        // The turn is over: the spells' saves it repeats (Hold Person), then a legendary monster
        // may take a legendary action.
        if let Some(ended) = self.fight.as_ref().filter(|c| !c.over).map(|c| c.current()).filter(|f| !f.out && !f.down).map(|f| f.who) {
            self.repeat_saves(ended);
            self.blinks(ended);
            self.drop_unseen(ended);
        }
        if let Some(ended) = self.fight.as_ref().filter(|c| !c.over).map(|c| c.current()).filter(|f| !f.out).map(|f| f.who) {
            self.areas_turn_end(ended);
            self.auras_turn_end(ended);
            if self.fight.as_ref().and_then(|c| c.fighter(ended)).is_some_and(|f| !f.out && !f.down) {
                self.inside_hurts(ended, true);
            }
        }
        // (Hurt enough from inside in this turn: a purple worm's save.)
        self.throws_up();
        if let Some(ended) = self.fight.as_ref().filter(|c| !c.over).map(|c| c.current().who) {
            self.legendary_step(ended);
            self.class_turn_end(ended);
            // (What it gave until the end of this turn.)
            self.rounds_run(ended, true);
            self.areas_turn_over(ended);
            // (A Vex it gave lapses at the end of its next turn.)
            self.mastery_turn_end(ended);
        }
        self.check_over();
        let Some(c) = &mut self.fight else { return };
        if c.over {
            self.end_combat();
            return;
        }
        c.walking.clear();
        // (Time Stop: the caster's next turn in a row, while it has some left and stands.)
        if let Some((who, n)) = c.stopped {
            let here = c.current();
            let again = here.who == who && n > 0 && !here.out && !here.down;
            c.stopped = again.then_some((who, n.saturating_sub(1)));
            if again {
                let name = self.who_name(who);
                self.fight_log(format!("{name}: {} ({})", crate::lang::tr_ui("another turn, time stopped"), n - 1));
                self.begin_turn();
                return;
            }
        }
        let Some(c) = &mut self.fight else { return };
        c.current += 1;
        if c.current >= c.order.len() {
            c.current = 0;
            c.round += 1;
            c.begun = false;
            let (r, fighters) = (c.round, c.order.len());
            c.log(format!("{} {r}", crate::lang::tr_ui("Round")));
            self.perf_round(r - 1, fighters);
            // Six seconds of the world's time: the clock goes on (it stands still meanwhile).
            self.round_passed();
            // Hostile characters near that noticed the party since join now (those without a
            // real-time chase too: a deserter standing guard).
            self.join_fight(true);
            // The party got away, or its foes can't get at it: the fight is over.
            if let Some(why) = self.got_away() {
                // (On an encounter's battle map getting away is a flight: `roadside.rs`.)
                self.roadside.got_away = why == "You got away.";
                self.fight_log(crate::lang::tr_ui(why).into_owned());
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
                self.end_combat();
                return;
            }
        }
        self.begin_turn();
    }

    /// Whether the current turn is the player's to play (the hero, a party member).
    pub(in crate::runtime) fn players_turn(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| !c.current().ai && c.walking.is_empty() && !c.over)
    }

    /// The party member (not the hero) whose turn the player plays now, standing: its uid. The camera follows it, the
    /// fight is seen through its eyes and its own bag is used (0.44). None on the hero's turn and everyone else's.
    pub(in crate::runtime) fn played_member(&self) -> Option<u32> {
        let c = self.fight.as_ref().filter(|c| !c.over)?;
        let f = c.current();
        match f.who.npc() {
            Some(uid) if f.side == Side::Party && !f.ai && !f.out && !f.down => Some(uid),
            _ => None,
        }
    }

    /// Who acts in the turn the player plays: the party member whose turn it is, else the hero (outside fights too).
    pub(in crate::runtime) fn acting(&self) -> Who {
        self.played_member().map_or(Who::HERO, Who::of)
    }

    /// Once a frame while fighting: walks on screen, the AI's turns, the player's input.
    pub(super) fn update_turns(&mut self, dt: f32, key_consumed: bool) {
        if self.fight.is_none() {
            return;
        }
        if let Some(c) = self.fight.as_mut().filter(|c| c.covered.1 > 0.0) {
            c.covered.1 -= dt;
        }
        // A reaction asked: the fight waits for the hero's answer (its window takes the input).
        if self.fight.as_ref().is_some_and(|c| c.pending_react.is_some()) {
            if self.fight.as_ref().and_then(|c| c.menu.as_ref()).is_some_and(|m| m.kind == menu::MenuKind::Reaction) {
                if !key_consumed {
                    self.fight_menu_input();
                }
            } else {
                self.resume_reaction(reactions::ReactChoice::Pass);
            }
            return;
        }
        let walks = self.update_walk(dt);
        // (Whoever is inside a creature goes where it goes.)
        self.settle_inside();
        if walks {
            return;
        }
        if self.fight.as_ref().is_some_and(|c| c.turn.told) {
            self.next_turn();
            return;
        }
        self.one_thing();
        // Foes that made peace (spared, a new faction, charmed out of it) or are gone (defeated by
        // a script or event, removed) leave the fight.
        self.drop_peaceful();
        // A click on a foe out of reach: the attack once the walk there is over.
        if let Some(t) = self.fight.as_mut().and_then(|c| c.then_attack.take()) {
            if let Err(why) = self.act_on(&Aim::Attack, t) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
        }
        // A right-click on items out of reach: picked up once next to them.
        if let Some(t) = self.fight.as_mut().and_then(|c| c.then_pick_up.take()) {
            let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return };
            let here = self.who_tile(me);
            if here.0.abs_diff(t.0) <= 1 && here.1.abs_diff(t.1) <= 1 {
                self.pick_up_at(me, t);
            }
        }
        // A click on a door out of reach: opened or shut once next to it.
        if let Some(uid) = self.fight.as_mut().and_then(|c| c.then_door.take()) {
            let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return };
            if let Some(Err(why)) = self.uid_index(uid).map(|i| self.use_door_in_fight(me, i)) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
        }
        // A figure falling in its `die` clip: the fight's end and the next AI move wait for it, at
        // most `bodies::FIGHT_WAIT` from its fall (not `turn fast`); the hero may go on.
        let wait = !self.fight.as_ref().is_some_and(|c| c.fast) && self.fight_wait() > 0.0;
        let over = self.fight.as_ref().is_some_and(|c| c.over);
        if over {
            if !wait {
                self.end_combat();
            }
            return;
        }
        // (Dead on its own turn, by an opportunity attack or a burst: the turn is over. One the player leads who only fell: the
        // player ends it.)
        if self.fight.as_ref().is_some_and(|c| c.pending_blow.is_none() && (c.current().out || (c.current().down && c.current().ai))) {
            self.next_turn();
            return;
        }
        let ai = self.fight.as_ref().is_some_and(|c| c.current().ai);
        if ai {
            if wait {
                return;
            }
            let Some(c) = self.fight.as_mut() else { return };
            c.ai_t -= dt;
            if c.ai_t > 0.0 {
                return;
            }
            // (Its attack clip plays out before its next attack or step, in the same pause; not `turn fast`.)
            let (fast, me) = (c.fast, c.current().who);
            if !fast && self.strike_left(me) > 0.0 {
                return;
            }
            let Some(c) = self.fight.as_mut() else { return };
            c.ai_t = if c.fast { 0.0 } else { 0.3 };
            self.ai_step();
        } else if !key_consumed {
            self.turn_input();
        }
    }

    /// Whether character `uid` takes part in the fight (its turns move it).
    pub(super) fn fighting(&self, uid: u32) -> bool {
        self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.who == Who::of(uid) && !f.out))
    }

    /// Autoplay `waitturn`: a fight is on and it is the hero's turn, nothing moving on screen,
    /// no finishing blow waiting, nothing of an attack still to be shown (`shown.rs`) and the hero not standing up.
    pub fn heros_turn(&self) -> bool {
        let _in = self.put_in_place();
        self.party_turn() && self.fight.as_ref().is_some_and(|c| c.current().who == Who::HERO) && self.loaded.entities.hero.lying.rise.is_none()
    }

    /// Autoplay `answer`: a dialog box (a line or a choice) is open.
    pub fn dialog_showing(&self) -> bool {
        self.ui.dialog_open()
    }

    /// Autoplay `waitpeace`: no fight is on (none began, or the last one ended), or the game is over.
    pub fn no_fight(&self) -> bool {
        self.fight.is_none() || self.game_over.is_some()
    }

    /// Autoplay `waitparty`: as [`Self::heros_turn`] for any turn the player plays, the hero's or a party member's
    /// (`combat=` says whose).
    pub fn party_turn(&self) -> bool {
        let _in = self.put_in_place();
        self.fight.as_ref().is_some_and(|c| c.current().side == Side::Party && !c.current().ai && c.walking.is_empty() && !c.over && c.pending_blow.is_none() && c.pending_react.is_none() && !self.events.runner.busy()) && self.shown_left() <= 0.0
    }
}
