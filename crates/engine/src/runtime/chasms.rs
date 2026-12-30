//! Chasms in play (0.43; the ground painted with a material that has a depth, `MaterialDef::depth`,
//! `ground::Chasm`): nobody walks in; a creature moved in against its will (shoved, pushed by a
//! spell, swept by a wave) makes a Dexterity saving throw to catch the edge (the effect's DC, else
//! the material's `fall_dc`) and lies Prone on the last ground square on a success; on a failure,
//! or when it can't act, it falls. A deadly chasm kills, and leaves no body and no loot; a shallow
//! one deals the SRD's falling damage (1d6 per 10 ft, at most 20d6) and the creature lies Prone at
//! the bottom: at the foot of the wall below the rim it fell from, drawn that deep, out of melee
//! with everyone above (shots and spells cross), until a Strength (Athletics) check climbs it out
//! (DC 10 up to 20 ft, 15 deeper; a climber or a flier needs none): its movement in a fight, a
//! moment outside one. A lava floor burns at the landing and at the start of each of its turns there;
//! a water floor halves the fall's damage for a DC 15 Athletics or Acrobatics check (SRD 5.2.1,
//! *Falling*). Fliers cross (a fight's grid already let them over low ground; outside fights the
//! hero's walk too) and fall when they stop flying over one. Jumping over is the hero's choice: a
//! click beyond a chasm offers *Jump across* when the gap is within the long jump
//! (`mouse.rs` `plan_leap`, in a fight `turns` `reachable`), in the small menu the lock menu uses.

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{self, draw_plain, draw_text, measure_plain, measure_text, Role};
use super::who::Who;
use super::Game;
use crate::grid::{feet_spot, feet_tile, TilePos};
use crate::ground::{Chasm, ChasmFloor};
use crate::srd::conditions::{self, Buff, Condition, ConditionSpec};
use crate::srd::DamageType;

/// The Strength (Athletics) DC to climb out of a chasm up to [`CLIMB_LOW_FT`] deep (SRD 5.2.1's
/// *Difficulty Class* table: easy), and of a deeper one (medium). The maintainer's numbers
/// (2026-12-18).
pub const CLIMB_DC_LOW: i32 = 10;
/// How far from the one in the chasm a comrade's rope still helps: 30 ft (9 m, six tiles), whatever the rope's length
/// (the maintainer, 2026-12-22: within the rope's reach and at most 9 m; every SRD rope is 50 ft or longer).
pub const ROPE_REACH_FT: i32 = 30;
pub const CLIMB_DC_HIGH: i32 = 15;
/// The deepest chasm (feet) climbed out of at [`CLIMB_DC_LOW`].
pub const CLIMB_LOW_FT: u32 = 20;
/// Lava at the bottom of a chasm: fire damage at the landing and at the start of each of the
/// creature's turns there (outside a fight every six seconds). SRD 5.2.1 has no rule for lava;
/// 10d10 is the d20 rules' long-standing figure for wading in lava (the 2014 Dungeon Master's
/// *Improvising Damage*), and its trap table's damage for a deadly danger.
pub const LAVA_DICE: &str = "10d10";
/// The DC of the check that halves a fall's damage into water or another liquid (SRD 5.2.1,
/// *Falling*: Strength (Athletics) or Dexterity (Acrobatics), the better one).
pub const WATER_DC: i32 = 15;
/// Seconds a climb out takes outside a fight before its check.
const CLIMB_SECS: f32 = 3.0;
/// Seconds a fall leaves a creature prone outside a fight (in one: until it stands up).
const PRONE_SECS: f32 = 1.0;
/// A walked way at least this many times as long as a jump's, and [`LONGER_BY`] tiles longer: the
/// jump is offered.
const LONGER_TIMES: usize = 2;
const LONGER_BY: usize = 5;

/// The Strength (Athletics) DC to climb out of a chasm `feet` deep.
pub fn climb_dc(feet: u32) -> i32 {
    if feet <= CLIMB_LOW_FT {
        CLIMB_DC_LOW
    } else {
        CLIMB_DC_HIGH
    }
}

/// Whether a gap of `gap_ft` is jumped by a long jump of `reach_ft` (the SRD's long jump: STR feet
/// after a 10-ft run-up, half from standing, more with Jump): only then is it offered.
pub fn within_jump(gap_ft: u32, reach_ft: u32) -> bool {
    gap_ft > 0 && gap_ft <= reach_ft
}

/// Whether a jump whose way is `leap` tiles long is offered beside a walked way `walked` tiles long
/// (None: none): when no walk gets there, or the walk is much longer.
pub fn jump_worth_it(walked: Option<usize>, leap: usize) -> bool {
    walked.is_none_or(|w| w >= leap * LONGER_TIMES && w >= leap + LONGER_BY)
}

/// The fall into a chasm `feet` deep: the falling dice ("" = too low to hurt).
pub fn chasm_fall_dice(feet: u32) -> String {
    super::movement::fall_dice(feet)
}

/// How a forced movement meets a chasm on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Edge {
    /// It stops on the last ground square: the creature won't go in (Compulsion, a panic's walk).
    Stops,
    /// The save to catch the edge against this DC (a spell's save DC, a shove's).
    Dc(i32),
    /// The save against the chasm's own DC (`MaterialDef::fall_dc`: Push mastery, a cage's bars).
    Chasms,
}

/// A leap over a chasm under way outside a fight: the hero walks to `edge`, jumps to `land` and
/// walks on to `goal`.
#[derive(Clone, Debug)]
pub(super) struct Leap {
    pub edge: TilePos,
    pub land: TilePos,
    pub goal: TilePos,
    pub jumped: bool,
}

/// What the chasm menu offers.
#[derive(Clone, Debug)]
pub(super) enum Offer {
    /// Outside a fight: the walk to the edge (`path`), the jump, the walk on.
    Leap { path: Vec<TilePos>, leap: Leap, feet: u32 },
    /// In a fight: the move along `path`, a jump over a chasm in it, landing on `land`.
    FightMove { path: Vec<TilePos>, land: TilePos, feet: u32 },
    /// At the bottom: climbing out against `dc` (0: no roll, a climber or a flier).
    Climb {
        dc: i32,
        /// A comrade above holds a rope: the check has advantage.
        rope: bool,
    },
}

/// The open menu.
#[derive(Clone, Debug)]
pub(super) struct ChasmMenu {
    offer: Offer,
    sel: usize,
    mouse: Vec2,
}

/// The chasms' state of the game.
#[derive(Default)]
pub(super) struct ChasmState {
    pub menu: Option<ChasmMenu>,
    pub leap: Option<Leap>,
    /// The hero climbing out outside a fight: seconds before the check.
    climbing: Option<f32>,
    /// Outside fights: seconds into the round (the lava's burning, the characters' tries).
    tick: f32,
    /// The last thing a chasm did (`chasm_last=`).
    pub last: String,
    /// The fight turn (round, whose) the hero was offered climbing out on, so *Stay* holds.
    offered: Option<(u32, usize)>,
    /// The hero at the bottom outside a fight said *Stay* (or left the menu): the climb is offered
    /// again only when asked (a click, E). Else, outside a fight, it is offered whenever the menu is
    /// shut: after a load, after a slip.
    stayed: bool,
}

impl Game {
    /// The chasm under tile `t` as the rules count it: none where a deck carries walkers over it
    /// (a bridge: [`Game::refresh_decks`]) or the collision layer paints the tile *Walkable*; a
    /// tile painted *Solid* is still a chasm (nobody walks in, whoever is pushed in falls).
    pub(super) fn chasm_at(&self, t: TilePos) -> Option<Chasm> {
        if self.loaded.bridged.contains(&t) {
            return None;
        }
        self.chasm_below(t)
    }

    /// The chasm whose floor lies under tile `t`, a deck over it or not (where one at its bottom
    /// lies: how deep, its floor).
    pub(super) fn chasm_below(&self, t: TilePos) -> Option<Chasm> {
        self.loaded.chasms.get(&t).and_then(|v| self.loaded.materials.chasm_of(*v))
    }

    /// The chasm under the feet at `p` (world pixels): its tile's, as every other rule counts it
    /// (a rim tile the chasm's outline only reaches into is ground), where no deck lies over it.
    pub(super) fn chasm_under(&self, p: Vec2) -> Option<Chasm> {
        if self.loaded.decks.covers(p) {
            return None;
        }
        self.chasm_at(feet_tile(p, self.ts()))
    }

    /// Whether `who` is a bystander, which nothing harms: a character that is no combatant (`CharacterDef::combatant`
    /// off: no hit points), or one who keeps out of others' fights ([`Game::keeps_out`]). No chasm takes it: it is not moved against its
    /// will, never falls, and no fall or lava hurts it.
    pub(super) fn bystander(&self, who: Who) -> bool {
        who != Who::HERO && self.who_index(who).is_some_and(|i| self.keeps_out(i))
    }

    /// Whether any tile of the space an `n`-tile creature takes with its feet on `t` is a chasm.
    pub(super) fn chasm_in_space(&self, t: TilePos, n: i32) -> Option<TilePos> {
        if n <= 1 {
            return self.chasm_at(t).map(|_| t);
        }
        crate::srd::combat::footprint(crate::srd::combat::space_anchor(t, n), n).into_iter().find(|p| self.chasm_at(*p).is_some())
    }

    /// The rim tile `who` fell from, while it is at the bottom of a chasm.
    pub(super) fn chasm_rim(&self, who: Who) -> Option<TilePos> {
        match who {
            // (The hero's is saved with the world, anyone else's with its map.)
            Who::HERO => self.world.place.in_chasm,
            _ => self.who_index(who).and_then(|i| self.loaded.entities[i].lying.in_chasm),
        }
    }

    /// Whether `who` is at the bottom of a chasm.
    pub(super) fn in_chasm(&self, who: Who) -> bool {
        self.chasm_rim(who).is_some()
    }

    fn set_chasm_rim(&mut self, who: Who, rim: Option<TilePos>) {
        match who {
            // (The hero's with the world: `chasm_rim`.)
            Who::HERO => self.world.place.in_chasm = rim,
            _ => {
                if let Some(i) = self.who_index(who) {
                    self.loaded.entities[i].lying.in_chasm = rim;
                    self.persist(i);
                }
            }
        }
    }

    /// Whether a melee attack between `a` and `b` can't reach for a chasm's depth: one lies at the
    /// bottom and the other stands above it (a flier reaches down).
    pub(super) fn chasm_apart(&self, a: Who, b: Who) -> bool {
        let (da, db) = (self.in_chasm(a), self.in_chasm(b));
        (da && !db && !self.who_flies(b)) || (db && !da && !self.who_flies(a))
    }

    /// How far below the ground `who` is drawn: a chasm's depth at the bottom of one (0 else).
    pub(super) fn chasm_sink(&self, who: Who) -> f32 {
        if !self.in_chasm(who) {
            return 0.0;
        }
        self.chasm_below(self.who_tile(who)).map_or(0.0, |c| c.depth)
    }

    /// A forced movement of `who` stopped at `rim` with chasm tile `at` next on its way (`who` stands
    /// on `rim` now): by `edge`, it stays there, or it makes the Dexterity saving throw to catch the
    /// edge (Prone on `rim` on a success) or falls. A flier is never moved in by it (it flies over),
    /// nor a bystander.
    pub(super) fn pushed_to_chasm(&mut self, who: Who, rim: TilePos, at: TilePos, edge: Edge) {
        let Some(chasm) = self.chasm_at(at) else { return };
        if self.who_flies(who) || self.in_chasm(who) || self.bystander(who) {
            return;
        }
        let dc = match edge {
            Edge::Stops => return,
            Edge::Dc(dc) => dc,
            Edge::Chasms => chasm.fall_dc as i32,
        };
        let name = self.who_name(who);
        // (One that can't act makes no save: it goes over.)
        let able = conditions::can_act(self.who_conditions(who));
        let saved = able && self.chasm_roll(who, "dex", dc, true);
        // (The save in the log: "Goblin (DEX, DC 13): failed".)
        if able {
            let tr = crate::lang::tr_ui;
            let said = if saved { tr("catches the edge") } else { tr("failed") };
            self.fight_log(format!("{name} ({}, {} {dc}): {said}", tr("DEX"), tr("DC")));
        }
        if saved {
            let secs = if self.fight.is_some() { 0.0 } else { PRONE_SECS };
            self.prone(who, secs);
            // (A party member's in its name, 0.44.)
            if self.fight.is_none() && self.chasm_said_to(who) {
                self.ui.toast(self.said_of(who, "You catch the edge.", "{} catches the edge."));
            }
            self.chasms.last = format!("caught:{}:dc{dc}", self.who_key(who));
            return;
        }
        self.chasms.last = format!("failed:{}:dc{dc}", self.who_key(who));
        // (Its death down there is the pusher's: the one whose spell it was, else whose turn it is.)
        let pusher = self.resolving.killer.or_else(|| self.fight.as_ref().map(|c| c.current().who).filter(|w| *w != who));
        self.blamed(pusher, |g| g.fall_into_chasm(who, rim, at, chasm));
    }

    /// A check or saving throw of `who`'s (`dex`, `athletics`) against `dc`: through the fight's
    /// rolls (the hero's into the roll log); a character without a stat block rolls a plain d20.
    fn chasm_roll(&mut self, who: Who, what: &str, dc: i32, save: bool) -> bool {
        self.chasm_roll_with(who, what, dc, save, crate::srd::Mode::Normal)
    }

    /// [`Self::chasm_roll`] with advantage or disadvantage from outside (a comrade's rope).
    fn chasm_roll_with(&mut self, who: Who, what: &str, dc: i32, save: bool, extra: crate::srd::Mode) -> bool {
        match self.who_check_with(who, what, dc, save, extra) {
            Some(r) => r.success == Some(true),
            None => {
                let d = crate::srd::dice::die(20) as i32;
                let d = if extra == crate::srd::Mode::Advantage { d.max(crate::srd::dice::die(20) as i32) } else { d };
                d >= dc
            }
        }
    }

    /// Whether `who` is of the party: the hero, or a member who joined (a summoned creature is none).
    fn of_the_party(&self, who: Who) -> bool {
        match self.who_index(who) {
            None => true,
            Some(i) => self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].summon.is_none(),
        }
    }

    /// Whether `who` carries a rope in its bag (an item whose SRD index is one of [`crate::srd::equipment::ROPES`]).
    fn holds_rope(&self, who: Who) -> bool {
        let rope = |id: &str| self.project.db.item(id).is_some_and(|d| crate::srd::equipment::ROPES.contains(&d.srd.as_str()));
        self.bag(who).iter().any(|s| rope(&s.item))
    }

    /// The comrade who lets a rope down to `who` at the bottom of a chasm (0.44): one of the party on this map within
    /// [`ROPE_REACH_FT`], not down there too, up and able to act, with a rope in its bag. `who` must be of the party; its own rope doesn't
    /// count (nobody above fastens it), so a lone hero gets none.
    pub(super) fn rope_above(&self, who: Who) -> Option<Who> {
        if !self.of_the_party(who) {
            return None;
        }
        // (Within the rope's reach, [`ROPE_REACH_FT`]: tiles counted as a fight counts them, 5 ft each.)
        let at = self.who_tile(who);
        let near = |t: (i32, i32)| (t.0 - at.0).abs().max((t.1 - at.1).abs()) * 5 <= ROPE_REACH_FT;
        let members = self.loaded.entities.iter().filter(|e| e.active && e.summon.is_none() && super::companions::up_in(&self.world, e)).map(|e| e.who());
        std::iter::once(Who::HERO)
            .chain(members)
            .filter(|&w| w != who)
            .find(|&w| !self.in_chasm(w) && self.who_hp(w).0 > 0 && conditions::can_act(self.who_conditions(w)) && self.holds_rope(w) && near(self.who_tile(w)))
    }

    /// `who` Prone for `secs` (0: until it stands up, a fight's way).
    fn prone(&mut self, who: Who, secs: f32) {
        let spec = ConditionSpec::new(Condition::Prone, secs);
        if self.fight.is_none() {
            self.give_condition(who, &spec);
        } else if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &spec);
        }
    }

    /// `who` falls from `rim` into the chasm at tile `at`: a deadly one kills it (no body, no loot;
    /// the hero's death is the game's); else the falling damage by its depth (a water floor halves it
    /// for a check, Feather Fall spares it), the lava's fire, and it lies at the bottom, Prone when
    /// the fall hurt (SRD 5.2.1, *Falling*). *Fell into a chasm* triggers fire. A bystander never
    /// falls.
    pub(super) fn fall_into_chasm(&mut self, who: Who, rim: TilePos, at: TilePos, chasm: Chasm) {
        if self.bystander(who) {
            return;
        }
        let name = self.who_name(who);
        let feet = chasm.feet();
        self.fight_log(format!("{name} {}", crate::lang::tr_ui("falls into the chasm")));
        if self.fight.is_none() {
            self.ui.toast(format!("{name} {}", crate::lang::tr_ui("falls into the chasm")));
        }
        // Down to the foot of the wall below the rim.
        let ts = self.ts();
        let n = self.space_n(who);
        // (Someone lies there already: the nearest free square of the chasm's bottom beside it.)
        let at = if self.who_at(at).is_some_and(|w| w != who) {
            let free = |t: TilePos| self.chasm_at(t).is_some() && self.who_at(t).is_none();
            (1..=2i32)
                .find_map(|r| {
                    let ring = (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) == r);
                    ring.map(|(dx, dy)| (at.0 + dx, at.1 + dy)).filter(|t| free(*t)).min_by_key(|t| (t.0 - rim.0).pow(2) + (t.1 - rim.1).pow(2))
                })
                .unwrap_or(at)
        } else {
            at
        };
        let spot = if n > 1 { self.space_feet(crate::srd::combat::space_anchor(at, n), n) } else { feet_spot(at, ts) };
        match self.who_index(who) {
            None => {
                self.player_mut().pos = spot;
                self.player_mut().move_target = None;
                self.player_mut().moving = false;
                self.mouse.order = None;
                self.chasms.leap = None;
            }
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                e.body.pos = spot;
                e.body.move_target = None;
                e.body.moving = false;
                self.occupy(i);
            }
        }
        if let Some(c) = &mut self.fight {
            // (Its walk this turn ends here.)
            if c.current().who == who {
                c.walking.clear();
                c.then_attack = None;
                c.then_pick_up = None;
                c.then_door = None;
            }
        }
        self.set_chasm_rim(who, Some(rim));
        if who == Who::HERO {
            self.chasms.stayed = false;
        }
        self.fire(crate::events::GameEvent::Fell, super::Source::Map);
        if let Some(uid) = who.npc() {
            self.fire(crate::events::GameEvent::Fell, super::Source::Entity(uid));
        }
        if chasm.deadly {
            self.chasms.last = format!("lost:{}", self.who_key(who));
            self.lost_in_chasm(who);
            return;
        }
        // (Feather Fall: down slowly, unhurt.)
        let feather = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, Buff::FeatherFall));
        let dice = if feather { String::new() } else { chasm_fall_dice(feet) };
        let mut dmg = if dice.is_empty() { 0 } else { self.chasm_dice(who, &dice) };
        // (Into water: the check that halves it, SRD 5.2.1.)
        if dmg > 0 && chasm.floor == ChasmFloor::Water {
            let ability = if self.check_bonus(who, "athletics") >= self.check_bonus(who, "acrobatics") { "athletics" } else { "acrobatics" };
            if self.chasm_roll(who, ability, WATER_DC, false) {
                dmg /= 2;
            }
        }
        if who == Who::HERO {
            self.moves.last_fall = Some((feet, dmg));
        }
        self.chasms.last = format!("fell:{}:{feet}ft:{dmg}", self.who_key(who));
        if dmg > 0 {
            self.chasm_hurt(who, dmg, DamageType::Bludgeoning, format!("{name}: "));
        }
        // (Not on one the fall killed: it burns no more, and is defeated once.)
        if chasm.floor == ChasmFloor::Lava && self.who_hp(who).0 > 0 {
            self.lava_burns(who);
        }
        if self.who_hp(who).0 > 0 && dmg > 0 && self.in_chasm(who) {
            let secs = if self.fight.is_some() { 0.0 } else { PRONE_SECS };
            self.prone(who, secs);
        }
        // (The one who acts outside a fight, the hero or a member walked alone: what can be done down there, at once.)
        if who == self.actor() && self.fight.is_none() && self.game_over.is_none() && self.in_chasm(who) {
            // (The zones down there first: one whose event runs now has the climb offered after it, `update_chasms`.)
            let held = self.events.runner.busy();
            self.zones_changed(false, false);
            if held || !self.events.runner.busy() {
                self.offer_climb();
            }
        }
    }

    /// `n` damage of type `t` to `who` (a fight's damage in one, else the world's; none to a
    /// bystander); `line`: how the fight's log says it.
    fn chasm_hurt(&mut self, who: Who, n: i32, t: DamageType, line: String) {
        if self.bystander(who) {
            return;
        }
        if self.fight.is_some() {
            self.resolving.said = Some(super::turns::Said::Line(line));
        }
        self.hurt_who(who, n, Some(t));
        // (One outside the fight that goes on took it: nothing was said.)
        self.resolving.said = None;
    }

    /// Rolls `dice` for `who` (the hero's into the roll log).
    fn chasm_dice(&mut self, who: Who, dice: &str) -> i32 {
        if who == Who::HERO {
            return self.world.roll_dice(dice).map_or(0, |r| r.total as i32);
        }
        crate::srd::Expr::parse(dice).map_or(0, |e| e.roll(&crate::srd::dice::NoMods).total.max(0) as i32)
    }

    /// The lava at the bottom burns `who` ([`LAVA_DICE`] fire).
    fn lava_burns(&mut self, who: Who) {
        let n = self.chasm_dice(who, LAVA_DICE);
        let name = self.who_name(who);
        self.chasms.last = format!("lava:{}:{n}", self.who_key(who));
        self.chasm_hurt(who, n, DamageType::Fire, format!("{name}: {} ", crate::lang::tr_ui("lava")));
    }

    /// `who` fell into a deadly chasm: dead, gone (no body, no loot). The hero's death is the
    /// game's; a character is defeated (its experience, its *Defeated* triggers, the fight's end)
    /// without a corpse; a companion falls as companions do (the party's rules come in 0.44).
    fn lost_in_chasm(&mut self, who: Who) {
        let name = self.who_name(who);
        match who {
            Who::HERO => {
                if self.fight.is_some() {
                    self.dies(Who::HERO);
                } else {
                    self.world.hero.hp = Some(0);
                    self.player_defeated();
                }
            }
            _ => {
                let Some(i) = self.who_index(who) else { return };
                // (One who can't die hangs on at the edge.)
                if self.spared(i) {
                    if let Some(rim) = self.chasm_rim(who) {
                        let to = self.rim_spot(who, rim);
                        let p = feet_spot(to, self.ts());
                        let e = &mut self.loaded.entities[i];
                        (e.body.pos, e.home, e.body.move_target, e.lying.in_chasm) = (p, p, None, None);
                        self.occupy(i);
                    }
                    return;
                }
                if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
                    (f.out, f.down) = (true, false);
                }
                self.fight_log(format!("{name} {}", crate::lang::tr_ui("is lost in the chasm")));
                self.set_hp_at(i, 0);
                if self.loaded.entities[i].summon.is_some() {
                    self.unsummon(i);
                } else {
                    let xp = self.loaded.entities[i].hostile;
                    self.defeat_gone(i, xp);
                }
                if self.fight.is_some() {
                    self.check_over();
                }
            }
        }
    }

    /// `who` tries to climb out of the chasm it lies in: a Strength (Athletics) check against
    /// [`climb_dc`] (none for a climber or a flier). In a fight it takes its movement (refused
    /// without any left). Ok(true): it stands on the rim it fell from (or the nearest free ground
    /// beside it); Ok(false): it slipped back; Err: why it can't try.
    pub(super) fn climb_out(&mut self, who: Who) -> Result<bool, &'static str> {
        let Some(rim) = self.chasm_rim(who) else { return Err("Not in a chasm") };
        let feet = self.chasm_below(self.who_tile(who)).map_or(0, |c| c.feet());
        if let Some(c) = &mut self.fight {
            if c.order.iter().any(|f| f.who == who) {
                if c.current().who != who {
                    return Err("Not its turn");
                }
                if c.turn.moved >= c.turn.speed {
                    return Err("No movement left");
                }
                c.turn.moved = c.turn.speed;
            }
        }
        let name = self.who_name(who);
        let free = self.who_flies(who) || self.who_climbs(who);
        let dc = climb_dc(feet);
        // (A comrade above with a rope: the check with advantage, 0.44.)
        let rope = if free { None } else { self.rope_above(who) };
        let mode = if rope.is_some() { crate::srd::Mode::Advantage } else { crate::srd::Mode::Normal };
        let ok = free || self.chasm_roll_with(who, "athletics", dc, false, mode);
        // (The check's DC in the log line, and whose rope helped; a climber or a flier rolls none.)
        let helped = rope.map(|w| crate::lang::tr_ui("{}'s rope: advantage").replacen("{}", &self.who_name(w), 1));
        let rolled = match &helped {
            _ if free => String::new(),
            Some(h) => format!(" ({} {dc}; {h})", crate::lang::tr_ui("DC")),
            None => format!(" ({} {dc})", crate::lang::tr_ui("DC")),
        };
        let toast = |said: String| match &helped {
            Some(h) => format!("{said} ({h})"),
            None => said,
        };
        let roped = if rope.is_some() { ":rope" } else { "" };
        if !ok {
            self.fight_log(format!("{name} {}{rolled}", crate::lang::tr_ui("slips back")));
            if self.fight.is_none() && self.chasm_said_to(who) {
                self.ui.toast(toast(self.said_of(who, "You slip back.", "{} slips back.")));
            }
            self.chasms.last = format!("slipped:{}:dc{dc}{roped}", self.who_key(who));
            return Ok(false);
        }
        let to = self.rim_spot(who, rim);
        let ts = self.ts();
        match self.who_index(who) {
            None => {
                let p = self.free_spot(self.player(), feet_spot(to, ts), super::Mover::HERO);
                self.player_mut().pos = if self.fight.is_some() { feet_spot(to, ts) } else { p };
                self.player_mut().move_target = None;
            }
            Some(i) => {
                let body = self.loaded.entities[i].body.clone();
                let uid = self.loaded.entities[i].uid;
                let p = if self.fight.is_some() { feet_spot(to, ts) } else { self.free_spot(&body, feet_spot(to, ts), super::Mover::itself(Who::of(uid))) };
                let e = &mut self.loaded.entities[i];
                e.body.pos = p;
                e.body.move_target = None;
                e.home = p;
                self.occupy(i);
            }
        }
        self.set_chasm_rim(who, None);
        if who == self.walked_who() {
            self.put_down();
        }
        if who == self.actor() {
            self.chasms.stayed = false;
        }
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::remove(l, Condition::Prone);
        }
        self.fight_log(format!("{name} {}{rolled}", crate::lang::tr_ui("climbs out")));
        if self.fight.is_none() && self.chasm_said_to(who) {
            self.ui.toast(toast(self.said_of(who, "You climb out.", "{} climbs out.")));
        }
        self.chasms.last = format!("climbed:{}:dc{}{roped}", self.who_key(who), if free { 0 } else { dc });
        Ok(true)
    }

    /// Whether a toast tells what `who` does at a chasm outside fights: the hero, or a party member (0.44; others only
    /// write in the fight's log).
    fn chasm_said_to(&self, who: Who) -> bool {
        who == Who::HERO || self.who_index(who).is_some_and(|i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()))
    }

    /// Where `who` climbing out stands: its rim tile, else the free ground tile nearest it.
    fn rim_spot(&self, who: Who, rim: TilePos) -> TilePos {
        let free = |t: TilePos| self.chasm_at(t).is_none() && !self.terrain_closed(t) && self.who_at(t).is_none_or(|w| w == who);
        if free(rim) {
            return rim;
        }
        for r in 1..=3i32 {
            let ring = (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) == r);
            if let Some(t) = ring.map(|(dx, dy)| (rim.0 + dx, rim.1 + dy)).filter(|t| free(*t)).min_by_key(|t| (t.0 - rim.0).pow(2) + (t.1 - rim.1).pow(2)) {
                return t;
            }
        }
        rim
    }

    /// The start of `who`'s turn in a fight, before anything else of it: the lava at the bottom
    /// burns.
    pub(super) fn chasm_turn_burns(&mut self, who: Who) {
        if self.in_chasm(who) && !self.swallowed(who) && self.chasm_below(self.who_tile(who)).is_some_and(|c| c.floor == ChasmFloor::Lava) {
            self.lava_burns(who);
        }
    }

    /// `who`'s turn in a fight begins at the bottom of a chasm (after standing up): the computer's
    /// fighters try to climb out at once; the hero (and whoever the player plays) is offered it.
    pub(super) fn chasm_turn(&mut self, who: Who, ai: bool) {
        if !self.in_chasm(who) || self.swallowed(who) {
            return;
        }
        if ai {
            let _ = self.climb_out(who);
            return;
        }
        self.offer_climb();
    }

    /// Opens the menu that offers climbing out (the hero at the bottom; in a fight once a turn).
    pub(super) fn offer_climb(&mut self) {
        let Some(who) = (match &self.fight {
            Some(c) if !c.current().ai => Some(c.current().who),
            Some(_) => None,
            None => Some(self.actor()),
        }) else {
            return;
        };
        if !self.in_chasm(who) || self.chasms.menu.is_some() {
            return;
        }
        if let Some(c) = &self.fight {
            if c.turn.moved >= c.turn.speed {
                return;
            }
            self.chasms.offered = Some((c.round, c.current));
        }
        // (As `climb_out`: a flier, a creature with a climbing speed and Spider Climb need no check.)
        let free = self.who_flies(who) || self.who_climbs(who);
        let dc = if free { 0 } else { climb_dc(self.chasm_below(self.who_tile(who)).map_or(0, |c| c.feet())) };
        let rope = !free && self.rope_above(who).is_some();
        self.open_chasm_menu(Offer::Climb { dc, rope });
    }

    /// The player's turn in a fight with the hero (or whom they play) at the bottom: the climb is
    /// offered once a turn, while movement is left.
    pub(super) fn chasm_turn_input(&mut self) {
        let Some(c) = &self.fight else { return };
        let me = c.current();
        if me.ai || !self.in_chasm(me.who) || self.chasms.offered == Some((c.round, c.current)) {
            return;
        }
        self.offer_climb();
    }

    /// Opens the chasm menu.
    pub(super) fn open_chasm_menu(&mut self, offer: Offer) {
        self.chasms.menu = Some(ChasmMenu { offer, sel: 0, mouse: input::mouse_pos() });
    }

    /// Every frame, outside the menus: a leap under way, the hero's climb, the rounds outside fights
    /// (the lava, the characters' tries), and whoever stands over a chasm without flying falls.
    pub(super) fn update_chasms(&mut self, dt: f32) {
        if self.loaded.chasms.is_empty() {
            self.chasms.leap = None;
            return;
        }
        self.update_leap();
        if self.fight.is_none() && self.game_over.is_none() {
            // (The one who acts climbs: the hero, a member walked alone.)
            let me = self.actor();
            if let Some(t) = &mut self.chasms.climbing {
                *t -= dt;
                if *t <= 0.0 {
                    self.chasms.climbing = None;
                    if self.climb_out(me) == Ok(false) {
                        self.offer_climb();
                    }
                }
            }
            // (The one who acts down there with the menu shut, not by *Stay*: offered again (a loaded game), once
            // no event's actions or window hold the game.)
            if self.in_chasm(me) && !self.chasms.stayed && self.chasms.climbing.is_none() && self.chasms.menu.is_none() && matches!(self.map_change.fade, super::Fade::None) && !self.events.runner.busy() && !self.modal() {
                // (The zones down there first, after a fall in a fight.)
                self.zones_changed(false, false);
                if !self.events.runner.busy() {
                    self.offer_climb();
                }
            }
            self.chasms.tick += dt;
            if self.chasms.tick >= conditions::ROUND {
                self.chasms.tick = 0.0;
                self.chasm_round();
            }
        }
        self.over_chasms();
    }

    /// A round outside fights: the lava burns those at the bottom, the characters there try to
    /// climb out.
    fn chasm_round(&mut self) {
        let down: Vec<Who> = std::iter::once(Who::HERO).filter(|w| self.in_chasm(*w)).chain(self.loaded.entities.iter().filter(|e| e.active && e.lying.in_chasm.is_some() && self.hp_of(e) > 0).map(|e| e.who())).collect();
        for who in down {
            // (The hero's death is the game's end: nobody climbs any more.)
        if who == Who::HERO && self.game_over.is_some() {
                continue;
            }
            self.chasm_turn_burns(who);
            // (Characters try by themselves; the member walked alone is the player's to climb, as the hero.)
            if who != Who::HERO && who != self.actor() && self.who_hp(who).0 > 0 && self.in_chasm(who) && conditions::can_act(self.who_conditions(who)) {
                let _ = self.climb_out(who);
            }
        }
    }

    /// Whoever stands over a chasm (its feet on a chasm's cell), not flying, not in the air, not at
    /// the bottom already, falls (no save: nothing to catch): a flier whose flying ended, one put
    /// there by a script.
    fn over_chasms(&mut self) {
        if self.game_over.is_none() && !self.in_chasm(Who::HERO) && !self.hero_jumping() && self.player().move_target.is_none() && !self.who_flies(Who::HERO) {
            if let Some(c) = self.chasm_under(self.player().pos) {
                let at = feet_tile(self.player().pos, self.ts());
                let rim = self.rim_near(at);
                self.chasms.last = format!("over:{}", self.who_key(Who::HERO));
                self.fall_into_chasm(Who::HERO, rim, at, c);
            }
        }
        let over: Vec<(u32, Chasm)> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.active && e.kind == crate::entity::EntityKind::Character && e.max_hp > 0 && self.hp_of(e) > 0 && e.lying.in_chasm.is_none() && e.body.move_target.is_none())
            .filter(|e| !self.route_jumping(e.who()) && !self.who_flies(e.who()))
            .filter_map(|e| Some((e.uid, self.chasm_under(e.body.pos)?)))
            .collect();
        for (uid, c) in over {
            let who = Who::of(uid);
            let at = self.who_tile(who);
            let rim = self.rim_near(at);
            self.chasms.last = format!("over:{}", self.who_key(who));
            self.fall_into_chasm(who, rim, at, c);
        }
    }

    /// The ground tile nearest `t` that is no chasm (where one over it climbs out to).
    fn rim_near(&self, t: TilePos) -> TilePos {
        for r in 1..=6i32 {
            let ring = (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) == r);
            if let Some(p) = ring.map(|(dx, dy)| (t.0 + dx, t.1 + dy)).filter(|p| self.chasm_at(*p).is_none() && !self.terrain_closed(*p)).min_by_key(|p| (p.0 - t.0).pow(2) + (p.1 - t.1).pow(2)) {
                return p;
            }
        }
        t
    }

    /// A leap under way (the one walked: the hero, a member walked alone): at the edge the jump starts; landed, the walk
    /// on to the goal.
    fn update_leap(&mut self) {
        let Some(l) = self.chasms.leap.clone() else { return };
        let (who, walker) = (self.actor(), self.walked_who());
        if self.fight.is_some() || self.in_chasm(who) {
            self.chasms.leap = None;
            return;
        }
        // (Its route still running, the jump not begun or not landed yet.)
        if self.route_jumping(walker) || self.mouse.order.is_some() || self.route_running(walker) {
            return;
        }
        if !l.jumped {
            let here = self.walked_tile();
            if here != l.edge {
                // (Stopped on the way: the leap is off.)
                self.chasms.leap = None;
                return;
            }
            let (dx, dy) = (l.land.0 - here.0, l.land.1 - here.1);
            self.start_route_for(walker, &[crate::routes::RouteStep::Through { on: true }, crate::routes::RouteStep::Jump { dx, dy }], false, false, false);
            self.chasms.last = format!("jump:{}:{},{}>{},{}", self.who_key(who), here.0, here.1, l.land.0, l.land.1);
            if let Some(m) = self.chasms.leap.as_mut() {
                m.jumped = true;
            }
            return;
        }
        self.chasms.leap = None;
        if l.goal != self.walked_tile() {
            self.hero_walk_to(l.goal);
        }
    }

    /// The menu's input (it pauses the world). Returns true while it is open.
    pub(super) fn update_chasm_menu(&mut self) -> bool {
        let Some(mut m) = self.chasms.menu.clone() else { return false };
        // (What it offered is no more: the climb with the hero out, a fight's move off its turn.)
        let gone = match &m.offer {
            Offer::Climb { .. } => !self.fight.as_ref().map_or(self.in_chasm(self.actor()), |c| self.in_chasm(c.current().who) && !c.current().ai),
            Offer::FightMove { .. } => self.fight.as_ref().is_none_or(|c| c.current().ai),
            Offer::Leap { .. } => self.fight.is_some(),
        };
        // (Nor while the screen fades to another map or a loaded game: it would hold the change up.)
        if gone || self.game_over.is_some() || !matches!(self.map_change.fade, super::Fade::None) {
            self.chasms.menu = None;
            return false;
        }
        if input::act_pressed(Act::Cancel) || input::mouse_pressed(MouseButton::Right) {
            self.chasms.menu = None;
            self.chasm_refused(&m.offer);
            return true;
        }
        let n = 2;
        if input::act_pressed(Act::Up) {
            m.sel = (m.sel + n - 1) % n;
        }
        if input::act_pressed(Act::Down) {
            m.sel = (m.sel + 1) % n;
        }
        let mut choose = input::act_pressed(Act::Confirm);
        let p = input::mouse_pos();
        let clicked = input::mouse_pressed(MouseButton::Left);
        if p != m.mouse || clicked {
            if let Some(k) = self.chasm_layout(&m).rows.iter().position(|r| r.contains(p)) {
                m.sel = k;
                choose |= clicked;
            }
        }
        m.mouse = p;
        let sel = m.sel;
        self.chasms.menu = Some(m);
        if choose {
            self.choose_chasm(sel);
        }
        true
    }

    /// The menu was left without what it offers: *Stay* holds at the bottom outside a fight; in a fight what the move was
    /// for (a foe to strike, items to take) is off with it.
    fn chasm_refused(&mut self, offer: &Offer) {
        self.chasms.stayed |= matches!(offer, Offer::Climb { .. }) && self.fight.is_none();
        if let (Offer::FightMove { .. }, Some(c)) = (offer, &mut self.fight) {
            (c.then_attack, c.then_pick_up, c.then_door) = (None, None, None);
        }
    }

    /// Row `k` of the menu was chosen (0: the jump or the climb, 1: *Stay*).
    fn choose_chasm(&mut self, k: usize) {
        let Some(m) = self.chasms.menu.take() else { return };
        if k != 0 {
            self.chasm_refused(&m.offer);
            return;
        }
        match m.offer {
            Offer::Leap { path, leap, .. } => self.start_leap(path, leap),
            Offer::FightMove { path, .. } => {
                if let Some(c) = &mut self.fight {
                    c.walking = path;
                }
            }
            Offer::Climb { .. } => {
                if self.fight.is_some() {
                    let who = self.fight.as_ref().map_or(Who::HERO, |c| c.current().who);
                    if let Err(why) = self.climb_out(who) {
                        self.ui.toast(crate::lang::tr_ui(why).into_owned());
                    }
                } else {
                    self.chasms.climbing = Some(CLIMB_SECS);
                }
            }
        }
    }

    /// The menu's first row as the player reads it (English: `draw_text` translates it).
    fn chasm_label(&self, m: &ChasmMenu) -> String {
        match &m.offer {
            Offer::Leap { feet, .. } | Offer::FightMove { feet, .. } => format!("Jump across ({})", crate::lang::feet(*feet as f32)),
            Offer::Climb { dc: 0, .. } => "Climb out".into(),
            Offer::Climb { dc, rope: true } => format!("Climb out (DC {dc}, with advantage)"),
            Offer::Climb { dc, rope: false } => format!("Climb out (DC {dc})"),
        }
    }

    /// Where the menu stands: beside the landing (a jump) or the hero (a climb), inside the screen.
    fn chasm_layout(&self, m: &ChasmMenu) -> MenuLayout {
        let s = super::ui::text_scale().max(1.0);
        let (title, row, hint) = ((20.0 * s).round(), (18.0 * s).round(), (14.0 * s).round());
        let _font = text::role(Role::Ui);
        let labels = [self.chasm_label(m), "Stay".to_string()];
        let pad = skin::inset() + 6.0 * s;
        let row_h = (row * 1.6).round();
        let inner = labels.iter().map(|l| measure_text(l, None, row as u16, 1.0).width + 24.0 * s).fold(measure_text("Chasm", None, title as u16, 1.0).width, f32::max).max(super::hints::measure_hint(super::lockmenu::HINT, hint));
        let w = inner + 2.0 * pad;
        let top = pad + title * 1.2;
        let h = top + row * 0.6 + row_h * labels.len() as f32 + hint * 1.8 + pad;
        // (Beside the creature it is about, as drawn (at the bottom: down there), keeping the
        // landing of a jump in sight too.)
        let ts = self.ts();
        let who = self.fight.as_ref().map_or(self.actor(), |c| c.current().who);
        let mut keep = vec![self.who_screen_rect(who)];
        if let Offer::Leap { leap: Leap { land, .. }, .. } | Offer::FightMove { land, .. } = &m.offer {
            let c = self.seen_on_screen(feet_spot(*land, ts) - vec2(0.0, ts * 0.5));
            let r = ts * self.view().upright_scale();
            keep.push(Rect::new(c.x - r, c.y - r * 0.6, 2.0 * r, 1.2 * r));
        }
        let at = self.popup_beside(&keep, w, h, 14.0 * s);
        let (x, y) = (at.x.round(), at.y.round());
        let rows = (0..labels.len()).map(|k| Rect::new(x + pad - 6.0 * s, y + top + row * 0.6 + k as f32 * row_h, w - 2.0 * pad + 12.0 * s, row_h)).collect();
        MenuLayout { panel: Rect::new(x, y, w, h), title_y: y + top - title * 0.2, rows, labels, sizes: (title, row, hint) }
    }

    /// Where `who`'s body is on the screen as it is drawn: on a deck's top, at a chasm's bottom.
    pub(super) fn who_screen_rect(&self, who: Who) -> Rect {
        let v = self.view();
        let (u, ts) = (v.upright_scale(), self.ts());
        let (feet, lift) = match self.who_index(who) {
            Some(i) => (self.loaded.entities[i].body.pos, self.entity_lift(&self.loaded.entities[i])),
            None => (self.player().pos, self.drawn_lift(super::Drawn::Player, self.player().pos)),
        };
        let n = self.space_n(who).max(1) as f32;
        let s = v.to_screen(feet) - vec2(0.0, lift * crate::render::iso::HEIGHT * u);
        let (w, h) = (ts * 0.7 * n * u, ts * 1.4 * n.sqrt() * u);
        Rect::new(s.x - w / 2.0, s.y - h, w, h)
    }

    /// Where a small menu `w` x `h` stands beside `keep[0]` (a creature's rect on the screen): right
    /// of it, else left, above, below; inside the screen, and over none of `keep` nor a part of the
    /// HUD drawn (the minimap, the hero's panel, the buttons) where one place does that; else the one
    /// that covers least of them, the creature counting most.
    pub(super) fn popup_beside(&self, keep: &[Rect], w: f32, h: f32, gap: f32) -> Vec2 {
        let Some(&body) = keep.first() else { return vec2(8.0, 8.0) };
        let (sw, sh) = (screen_width(), screen_height());
        let c = body.center();
        let tries = [vec2(body.right() + gap, c.y - h / 2.0), vec2(body.x - gap - w, c.y - h / 2.0), vec2(c.x - w / 2.0, body.y - gap - h), vec2(c.x - w / 2.0, body.bottom() + gap)];
        let clamp = |p: Vec2| vec2(p.x.clamp(8.0, (sw - w - 8.0).max(8.0)), p.y.clamp(8.0, (sh - h - 8.0).max(8.0)));
        let over = |a: Rect, b: Rect| (a.right().min(b.right()) - a.x.max(b.x)).max(0.0) * (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0.0);
        let hud = self.hud.seen.borrow();
        let cost = |p: Vec2| {
            let r = Rect::new(p.x, p.y, w, h);
            keep.iter().enumerate().map(|(k, &o)| over(r, o) * if k == 0 { 100.0 } else { 10.0 }).sum::<f32>() + hud.iter().map(|&o| over(r, o)).sum::<f32>()
        };
        let tries = tries.map(clamp);
        tries.iter().copied().find(|&p| cost(p) == 0.0).unwrap_or_else(|| tries.iter().copied().min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(tries[0]))
    }

    /// The menu (after the HUD and windows).
    pub(super) fn draw_chasm_menu(&self) {
        let Some(m) = &self.chasms.menu else { return };
        let _font = text::role(Role::Ui);
        let lay = self.chasm_layout(m);
        let p = lay.panel;
        let (title, row, hint) = lay.sizes;
        skin::panel(p.x, p.y, p.w, p.h);
        let pad = skin::inset() + 6.0 * super::ui::text_scale().max(1.0);
        draw_text("Chasm", p.x + pad, lay.title_y, title, skin::title());
        for (k, r) in lay.rows.iter().enumerate() {
            let lit = k == m.sel;
            if lit && !skin::cursor(*r, Color::new(0.85, 0.72, 0.38, 0.28)) {
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, skin::line(0.9));
            }
            let c = if lit { skin::highlight() } else { skin::normal() };
            draw_text(&lay.labels[k], r.x + 12.0, r.y + r.h * 0.5 + row * 0.35, row, c);
        }
        let hw = super::hints::measure_hint(super::lockmenu::HINT, hint);
        super::hints::draw_hint(super::lockmenu::HINT, p.x + (p.w - hw) / 2.0, skin::hint_baseline(p.bottom()), hint, skin::dim());
        let _ = (draw_plain, measure_plain);
    }

    /// `chasm_menu=`: the open menu, `jump:FEET>jump` / `climb:dcN>stay` (after `>` the row chosen
    /// now), else `-`.
    pub(super) fn chasm_menu_status(&self) -> String {
        let Some(m) = &self.chasms.menu else { return "-".into() };
        let what = match &m.offer {
            Offer::Leap { feet, leap, .. } => format!("jump:{feet}ft@{},{}", leap.land.0, leap.land.1),
            Offer::FightMove { feet, land, .. } => format!("jump:{feet}ft@{},{}", land.0, land.1),
            Offer::Climb { dc, rope } => format!("climb:dc{dc}{}", if *rope { ":rope" } else { "" }),
        };
        let first = if matches!(m.offer, Offer::Climb { .. }) { "climb" } else { "jump" };
        format!("{what}>{}", if m.sel == 0 { first } else { "stay" })
    }

    /// `chasm=`: who lies at the bottom of a chasm, `NAME@X,Y<RIM_X,RIM_Y` (the hero as `player`),
    /// `:climbing` while the hero climbs; `-` for nobody. With `last=` what a chasm did last
    /// (`caught:NAME:dcN`, `failed:NAME:dcN`, `fell:NAME:FEETft:DAMAGE`, `lost:NAME`, `lava:NAME:N`,
    /// `slipped:NAME:dcN`, `climbed:NAME:dcN`, `jump:NAME:X,Y>X,Y`, `over:NAME`).
    pub(super) fn chasm_status(&self) -> String {
        let mut down: Vec<String> = Vec::new();
        let at = |w: Who, rim: TilePos| {
            let t = self.who_tile(w);
            format!("{}@{},{}<{},{}", self.who_key(w), t.0, t.1, rim.0, rim.1)
        };
        if let Some(rim) = self.world.place.in_chasm {
            down.push(at(Who::HERO, rim) + if self.chasms.climbing.is_some() { ":climbing" } else { "" });
        }
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            if let Some(rim) = e.lying.in_chasm {
                down.push(at(e.who(), rim));
            }
        }
        let list = if down.is_empty() { "-".to_string() } else { down.join(",") };
        let last = if self.chasms.last.is_empty() { "-" } else { &self.chasms.last };
        format!("{list} last={last}")
    }

    /// Where the open chasm menu's row `which` is (`jump`, `climb` or 0: the first; `stay` or 1),
    /// for autoplay's `chasmmenu`: the middle of its row on the screen.
    pub fn chasm_choice_pos(&self, which: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let m = self.chasms.menu.as_ref()?;
        let k = match which {
            "jump" | "climb" | "0" => 0,
            "stay" | "1" => 1,
            _ => return None,
        };
        Some(self.chasm_layout(m).rows[k].center())
    }

    /// Whether the chasm menu is open.
    pub(super) fn chasm_menu_open(&self) -> bool {
        self.chasms.menu.is_some()
    }

    /// A fight's move for a fighter the player plays: when its way jumps over a chasm, the jump is
    /// offered first (true: the menu opened, the walk waits for it).
    pub(super) fn offer_fight_jump(&mut self, path: &[TilePos]) -> bool {
        let Some(c) = &self.fight else { return false };
        if c.current().ai {
            return false;
        }
        let mut from = self.who_tile(c.current().who);
        for &t in path {
            let span = (t.0 - from.0).abs().max((t.1 - from.1).abs());
            if span > 1 {
                let d = ((t.0 - from.0).signum(), (t.1 - from.1).signum());
                let over = (1..span).any(|k| self.chasm_at((from.0 + d.0 * k, from.1 + d.1 * k)).is_some());
                if over {
                    let feet = (span as u32 - 1) * crate::srd::combat::FEET_PER_TILE;
                    self.open_chasm_menu(Offer::FightMove { path: path.to_vec(), land: t, feet });
                    return true;
                }
            }
            from = t;
        }
        false
    }

    /// Autoplay `chasm …`: `push NAME|player DX DY [TILES] [dc N]` moves a creature against its
    /// will (as a shove or a spell's push: the save to catch the edge against N, else the chasm's
    /// own DC), `climb [NAME|player]` tries to climb out (in a fight on its turn), `fall NAME|player
    /// X Y` drops it into the chasm at tile X Y from where it stands (no save), `at X Y` says the
    /// chasm there (`depth/floor/deadly/dc` or `-`), `lift NAME|player` how high it is drawn over the
    /// ground (world pixels, one decimal: below 0 at the bottom of a chasm). Returns what happened,
    /// then `chasm=`. A bystander is neither pushed nor dropped: `NAME is a bystander`.
    pub fn chasm_command(&mut self, line: &str) -> String {
        let _in = self.put_in_place();
        let a: Vec<&str> = line.split_whitespace().collect();
        let arg = |k: usize| a.get(k).copied().unwrap_or("");
        let who = |g: &Game, key: &str| -> Option<Who> {
            if key.is_empty() || key.eq_ignore_ascii_case("player") {
                return Some(Who::HERO);
            }
            if let Some(w) = g.who_by_key(key) {
                return Some(w);
            }
            g.loaded.entities.iter().find(|e| e.active && (e.name.eq_ignore_ascii_case(key) || e.def == key)).map(|e| e.who())
        };
        let out = match arg(0) {
            "push" | "fall" if who(self, arg(1)).is_some_and(|w| self.bystander(w)) => format!("{} is a bystander", arg(1)),
            "push" => match who(self, arg(1)) {
                Some(w) => {
                    let (dx, dy) = (arg(2).parse::<i32>().unwrap_or(0), arg(3).parse::<i32>().unwrap_or(0));
                    let tiles = arg(4).parse::<i32>().unwrap_or(1);
                    let edge = a.iter().position(|x| *x == "dc").and_then(|k| a.get(k + 1)).and_then(|n| n.parse().ok()).map_or(Edge::Chasms, Edge::Dc);
                    let here = self.who_tile(w);
                    let from = (here.0 - dx.signum(), here.1 - dy.signum());
                    let n = self.force_move(w, from, tiles, false, edge);
                    format!("moved {n}")
                }
                None => format!("no one called {}", arg(1)),
            },
            "climb" => match who(self, arg(1)) {
                Some(w) => match self.climb_out(w) {
                    Ok(true) => "climbed".into(),
                    Ok(false) => "slipped".into(),
                    Err(e) => e.to_string(),
                },
                None => format!("no one called {}", arg(1)),
            },
            "fall" => match who(self, arg(1)) {
                Some(w) => {
                    let t = (arg(2).parse().unwrap_or(-1), arg(3).parse().unwrap_or(-1));
                    match self.chasm_at(t) {
                        Some(c) => {
                            let rim = self.who_tile(w);
                            self.fall_into_chasm(w, rim, t, c);
                            "fell".into()
                        }
                        None => "no chasm there".into(),
                    }
                }
                None => format!("no one called {}", arg(1)),
            },
            // How high `who` is drawn: lifted (a deck, Levitate) or sunk (a chasm's floor) at its feet, and the lowest
            // point of the pose it shows now over its feet (a flyer's hover; world pixels, 0 standing on them).
            "lift" => match who(self, arg(1)) {
                Some(w) => {
                    let (lift, look, gear, pose) = match self.who_index(w) {
                        Some(i) => {
                            let e = &self.loaded.entities[i];
                            (self.entity_lift(e), Some(e.person.appearance.clone()), self.character_gear(self.gear_of(e), &e.person.carrying, None), (e.body.facing, self.npc_anim(i)))
                        }
                        None => (self.drawn_lift(super::Drawn::Player, self.player().pos), self.player_appearance(), self.player_gear(), (self.player().facing, self.player_anim())),
                    };
                    let low = look.as_ref().and_then(|a| self.model_cell(a, &gear, pose).map(|c| (c.feet.y - c.drawn.bottom()) / c.px.max(1e-3) * self.look_size(a)));
                    format!("lift={lift:.1} pose_low={}", low.map_or("-".into(), |l| format!("{l:.1}")))
                }
                None => format!("no one called {}", arg(1)),
            },
            "at" => {
                let t = (arg(1).parse().unwrap_or(-1), arg(2).parse().unwrap_or(-1));
                self.chasm_at(t).map_or("-".into(), |c| format!("{}/{:?}/{}/{}", c.depth, c.floor, c.deadly, c.fall_dc))
            }
            _ => "push NAME DX DY [TILES] [dc N] | climb [NAME] | fall NAME X Y | at X Y | lift NAME".into(),
        };
        format!("{out} chasm={}", self.chasm_status())
    }
}

/// Where the chasm menu's parts are (the interface's pixels).
struct MenuLayout {
    panel: Rect,
    title_y: f32,
    rows: Vec<Rect>,
    labels: [String; 2],
    sizes: (f32, f32, f32),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The climb's DC by depth, the jump's offer by distance, the fall's dice by depth (feet from
    /// world pixels: a tile is 32 px, 5 ft).
    #[test]
    fn chasm_numbers_by_the_rules() {
        assert_eq!((climb_dc(5), climb_dc(20), climb_dc(25), climb_dc(300)), (10, 10, 15, 15));
        // Strength 15: 15 ft with a run-up (three tiles of gap), 7 from standing (one tile).
        let (run, stand) = (super::super::movement::long_jump_ft(15, true), super::super::movement::long_jump_ft(15, false));
        assert!(within_jump(15, run) && !within_jump(20, run) && within_jump(5, stand) && !within_jump(10, stand) && !within_jump(0, run));
        // No walk: offered; a walk twice as long and five tiles longer: offered; a short detour: not.
        assert!(jump_worth_it(None, 6) && jump_worth_it(Some(17), 6) && !jump_worth_it(Some(11), 6) && !jump_worth_it(Some(6), 2));
        let chasm = |depth: f32| Chasm { depth, floor: ChasmFloor::Dark, deadly: false, fall_dc: 12 };
        assert_eq!([64.0, 63.0, 128.0, 320.0, 10_000.0].map(|d| chasm(d).feet()), [10, 9, 20, 50, 1562]);
        assert_eq!([64.0, 63.0, 128.0, 320.0, 10_000.0].map(|d| chasm_fall_dice(chasm(d).feet())), ["1d6", "", "2d6", "5d6", "20d6"].map(String::from));
        assert_eq!(climb_dc(chasm(128.0).feet()), CLIMB_DC_LOW);
        assert_eq!(climb_dc(chasm(160.0).feet()), CLIMB_DC_HIGH);
    }
}
