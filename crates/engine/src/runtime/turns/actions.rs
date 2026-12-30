//! The SRD 5.2.1's actions in combat: Attack (with Multiattack and the off-hand's bonus attack, Grapple and
//! Shove as the Unarmed Strike's options), Magic (a spell), Dash, Disengage, Dodge, Help, Hide, Ready, Search,
//! Utilize (an item); the checks and saving throws they roll. (Influence and Study are no entries of the bar:
//! dialogs and events roll those checks.)

use super::{Aim, Side, Who};
use crate::grid::{feet_spot, TilePos};
use crate::runtime::attackask::Asked;
use crate::runtime::Game;
use crate::srd::conditions::{self, Condition, ConditionSpec};
use crate::srd::{Mode, RollRecord};

/// The action bar's entries, in its order (keys 1-8 pick the first eight).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum TurnAct {
    Attack,
    /// The Magic action (SRD 5.2.1; *Cast a Spell* before): a spell, also one from an item.
    Magic,
    /// A class action (Rage, Second Wind…): each press the next one.
    Class,
    Dash,
    Disengage,
    Dodge,
    Help,
    Hide,
    Ready,
    Search,
    Grapple,
    Shove,
    OffHand,
    EndTurn,
}

impl TurnAct {
    pub const BAR: [TurnAct; 14] = [TurnAct::Attack, TurnAct::Magic, TurnAct::Class, TurnAct::Dash, TurnAct::Disengage, TurnAct::Dodge, TurnAct::Help, TurnAct::Hide, TurnAct::Ready, TurnAct::Search, TurnAct::Grapple, TurnAct::Shove, TurnAct::OffHand, TurnAct::EndTurn];

    pub fn label(self) -> &'static str {
        match self {
            TurnAct::Attack => "Attack",
            TurnAct::Magic => "Magic",
            TurnAct::Class => "Class",
            TurnAct::Dash => "Dash",
            TurnAct::Disengage => "Disengage",
            TurnAct::Dodge => "Dodge",
            TurnAct::Help => "Help",
            TurnAct::Hide => "Hide",
            TurnAct::Ready => "Ready",
            TurnAct::Search => "Search",
            TurnAct::Grapple => "Grapple",
            TurnAct::Shove => "Shove",
            TurnAct::OffHand => "Off-hand",
            TurnAct::EndTurn => "End turn",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            TurnAct::Attack => "attack",
            TurnAct::Magic => "magic",
            TurnAct::Class => "class",
            TurnAct::Dash => "dash",
            TurnAct::Disengage => "disengage",
            TurnAct::Dodge => "dodge",
            TurnAct::Help => "help",
            TurnAct::Hide => "hide",
            TurnAct::Ready => "ready",
            TurnAct::Search => "search",
            TurnAct::Grapple => "grapple",
            TurnAct::Shove => "shove",
            TurnAct::OffHand => "offhand",
            TurnAct::EndTurn => "end",
        }
    }

    pub fn parse(s: &str) -> Option<TurnAct> {
        // (`cast`: the Magic action's id before the SRD 5.2.1 named it.)
        if s.trim().eq_ignore_ascii_case("cast") {
            return Some(TurnAct::Magic);
        }
        TurnAct::BAR.into_iter().find(|a| a.id().eq_ignore_ascii_case(s.trim()))
    }
}

impl Game {
    /// A check (or `save`) of a combatant: the hero's own, a character's from its stat block;
    /// into the roll log ("Grumbold: Athletics").
    pub(in crate::runtime) fn who_check(&mut self, who: Who, what: &str, dc: i32, save: bool) -> Option<RollRecord> {
        self.who_check_with(who, what, dc, save, Mode::Normal)
    }

    /// [`Self::who_check`] with advantage or disadvantage from outside the roller (`extra`: a comrade's rope on the
    /// climb out of a chasm), combined with its own.
    pub(in crate::runtime) fn who_check_with(&mut self, who: Who, what: &str, dc: i32, save: bool, extra: Mode) -> Option<RollRecord> {
        // (Aura of Protection: a paladin's CHA on the saves of allies near it.)
        // (Bless / Bane on saves: a die, counted like the aura.)
        // (A party member's magic items on saves: the hero's are in its training.)
        let items = if save && who != Who::HERO { self.bonus_of(who, crate::classes::BonusTo::Saves) } else { 0 };
        // (Slow: -2 on Dexterity's.)
        let aura = if save { self.aura_bonus(who) + self.buff_roll(who, false) + conditions::save_bonus(self.who_conditions(who), what) + items } else { 0 };
        let mut rec = self.who_check_once(who, what, dc, save, aura, extra)?;
        // (A party member's Heroic Inspiration: its failed check or save is rolled again, 0.44; the hero's is in
        // `WorldState::check`.)
        if who != Who::HERO && rec.success == Some(false) && self.holds_inspiration(who) && self.spend_heroic(who) {
            rec = self.who_check_once(who, what, dc, save, aura, extra)?;
            rec.label = format!("{} ({})", rec.label, crate::state::HEROIC_REROLL);
        }
        // A failed save: Bardic Inspiration's die, Indomitable's second roll.
        if save {
            let (w, d) = (what.to_string(), dc);
            if let Some(r) = self.rescue_save(who, &rec, move |g| g.who_check_once(who, &w, d, true, aura, extra)) {
                return Some(r);
            }
            // (Legendary Resistance: a monster's failed save becomes a success.)
            if rec.success == Some(false) && who != Who::HERO && self.legendary_resist(who) {
                rec.success = Some(true);
            }
        }
        Some(rec)
    }

    /// One roll of [`Self::who_check`] (`aura`: the bonus to saves, `extra`: advantage from outside).
    fn who_check_once(&mut self, who: Who, what: &str, dc: i32, save: bool, aura: i32, extra: Mode) -> Option<RollRecord> {
        // (Rage: advantage on STR checks and saves.)
        let class_mode = if save { self.class_save_mode(who, what).combine(self.buff_save_mode(who, what)) } else { self.class_save_mode(who, what) };
        // (Dodge: DEX saves with advantage, SRD 5.2.1.)
        let class_mode = if save && what.eq_ignore_ascii_case("dex") && self.dodge_holds(who) { class_mode.combine(Mode::Advantage) } else { class_mode };
        // (A hobgoblin captain's Aura of Authority: on saving throws too.)
        let class_mode = if save && self.rallied(who) { class_mode.combine(Mode::Advantage) } else { class_mode };
        let class_mode = class_mode.combine(extra);
        // (The hero rolls with his own scores and training; everyone else with the stat block.)
        if who == Who::HERO {
            let mut rec = self.world.check(what, dc - aura, class_mode, save)?;
            if aura != 0 {
                (rec.modifier, rec.total, rec.dc) = (rec.modifier + aura as i64, rec.total + aura as i64, dc);
                if let Some(last) = self.world.dice.rolls.last_mut() {
                    *last = rec.clone();
                }
            }
            return Some(rec);
        }
        let block = self.who_block(who)?;
        let spec = crate::srd::Spec::parse(what, save)?;
        let profs: std::collections::BTreeSet<String> = block.proficiencies.iter().map(|p| crate::srd::abilities::proficiency_id(p)).collect();
        let roller = crate::srd::check::Roller { abilities: &block.abilities, proficiencies: &profs, level: block.proficiency_level(), training: None };
        let r = conditions::rules(self.who_conditions(who));
        let mode = if (save && r.save_disadvantage) || (!save && r.check_disadvantage) || conditions::check_banes(self.who_conditions(who), spec.ability, save) { class_mode.combine(Mode::Disadvantage) } else { class_mode };
        // (Guidance's die, Enhance Ability's and Beacon of Hope's advantage.)
        let (adv, dice, spent) = conditions::check_boons(self.who_conditions(who), spec.ability, &spec.proficiency, save);
        let mode = if adv { mode.combine(Mode::Advantage) } else { mode };
        // (The party member who acts outside a fight checks as the hero does: by the light where it stands, seen with its
        // darkvision, the travel pace, a member near it who knows the skill helping: `checks.rs`, 0.44.)
        let name = self.who_name(who);
        let (mode, fails, helper) = if !save && self.fight.is_none() && who == self.actor() { self.world.terms_of(&spec, mode, &[], Some(&name)) } else { (mode, false, None) };
        let die: i32 = dice.iter().map(|d| crate::srd::Expr::parse(d).map(|e| e.roll(&crate::srd::dice::NoMods).total).unwrap_or(0) as i32).sum();
        if spent {
            if let Some(l) = self.who_conditions_mut(who) {
                conditions::spend_check_dice(l);
            }
        }
        // (Exhaustion: 2 less a level on every d20 test, SRD 5.2.1.)
        let aura = aura + die - conditions::d20_penalty(self.who_conditions(who));
        let mut rec = spec.roll_at_least(&roller, dc - aura, mode, conditions::check_floor(self.who_conditions(who), spec.ability));
        if aura != 0 {
            (rec.modifier, rec.total, rec.dc) = (rec.modifier + aura as i64, rec.total + aura as i64, dc);
        }
        rec.label = format!("{name}: {}", rec.label);
        if let Some(h) = &helper {
            rec.label = format!("{} ({h} helps)", rec.label);
        }
        if fails {
            rec.success = Some(false);
            rec.dice = "fails (condition)".into();
            rec.natural = 0;
            rec.total = 0;
        }
        self.world.log_roll(rec.clone());
        Some(rec)
    }

    /// The best aura bonus to `who`'s saving throws: the CHA modifier (at least 1) of a fighter
    /// on its side with Aura of Protection within the aura's reach (itself included).
    fn aura_bonus(&self, who: Who) -> i32 {
        let Some(c) = &self.fight else { return 0 };
        let side = c.fighter(who).map(|f| f.side);
        c.order
            .iter()
            .filter(|f| Some(f.side) == side && !f.out && !f.down)
            .filter_map(|f| {
                let t = self.who_traits(f.who)?;
                let (feet, bonus, _) = t.aura?;
                if !bonus || (self.who_dist(f.who, who) as u32 * 5) > feet {
                    return None;
                }
                Some(self.who_mod(f.who, crate::srd::Ability::Cha).max(1))
            })
            .max()
            .unwrap_or(0)
    }

    /// Whether the current fighter can still take `act` (the action / bonus action is free, it
    /// has a target where one is needed), else why not.
    pub(in crate::runtime) fn act_ready(&self, act: TurnAct) -> Result<(), &'static str> {
        let Some(c) = &self.fight else { return Err("No fight") };
        let t = &c.turn;
        match act {
            TurnAct::EndTurn => Ok(()),
            TurnAct::OffHand => {
                // (Nick: the extra attack comes with the Attack action instead, once a turn.)
                if t.bonus && !self.nick_ready(c.current().who) {
                    Err("Bonus action used")
                } else if !t.attacked {
                    Err("Attack first")
                } else if self.offhand_specs(c.current().who).is_empty() {
                    Err("No off-hand weapon")
                } else if !t.light || !self.hand_light(c.current().who, true) {
                    // (Two-weapon fighting: light weapons in both hands; the right hand's attacked
                    // already, also when it was thrown.)
                    Err("Both weapons must be light")
                } else {
                    Ok(())
                }
            }
            // (Grapple and Shove are an Unarmed Strike's options: one of the Attack action's attacks, SRD 5.2.1.)
            TurnAct::Attack | TurnAct::Grapple | TurnAct::Shove if t.attacks_left > 0 && t.begun => Ok(()),
            // (Raging: none, whatever it knows; a spell cast before may still be used again.)
            TurnAct::Magic if self.raging(c.current().who) && self.cast_options(c.current().who).is_empty() && !self.cast_rows(c.current().who).is_empty() => Err("No spells while raging"),
            TurnAct::Magic if self.cast_options(c.current().who).is_empty() && self.item_casts(c.current().who).iter().all(|x| x.1.is_some()) && self.worn_uses(c.current().who).is_empty() => Err("No spells"),
            // (What an item does while worn is ended with a Bonus Action or for nothing.)
            TurnAct::Magic if t.action && self.worn_uses(c.current().who).iter().any(|u| u.1 && u.2.is_none()) => Ok(()),
            // (Fast Hands: a wand or a staff with the bonus action.)
            TurnAct::Magic if t.action && self.utilizes_with_bonus(c.current().who) && self.item_casts(c.current().who).iter().any(|x| x.1.is_none()) => Ok(()),
            TurnAct::Class if self.class_rows(c.current().who).is_empty() => Err("No class actions"),
            // (Class actions cost what they cost: some are bonus actions or free.)
            TurnAct::Class => Ok(()),
            _ if t.action => Err("Action used"),
            _ => Ok(()),
        }
    }

    /// Takes an action of the bar that needs no target (Dash, Disengage, Dodge, Hide, Ready,
    /// Search, End turn); targeted ones set the cursor's aim.
    pub(in crate::runtime) fn take_act(&mut self, act: TurnAct) -> Result<(), &'static str> {
        self.act_ready(act)?;
        let who = self.fight.as_ref().ok_or("No fight")?.current().who;
        let name = self.who_name(who);
        let say = |g: &mut Game, what: &str| g.fight_log(format!("{name}: {}", crate::lang::tr_ui(what)));
        match act {
            TurnAct::EndTurn => {
                self.next_turn();
                return Ok(());
            }
            // Attack with a weapon that can be thrown too: strike or throw? (The choice window.)
            TurnAct::Attack if self.open_fight_menu(super::menu::MenuKind::Attack, self.attack_rows(who)) => return Ok(()),
            // Held (a monster's grapple, a web): Grapple tries to escape instead.
            TurnAct::Grapple if self.escape_dc(who).is_some() => {
                // (Escaping takes the action, SRD 5.2.1: not one attack of it.)
                if self.fight.as_ref().is_some_and(|c| c.turn.action) {
                    return Err("Action used");
                }
                self.escape(who);
                if let Some(c) = &mut self.fight {
                    c.turn.action = true;
                }
                return Ok(());
            }
            // On fire: the same button puts it out (once nothing holds it).
            TurnAct::Grapple if conditions::burning(self.who_conditions(who)) => {
                if self.fight.as_ref().is_some_and(|c| c.turn.action) {
                    return Err("Action used");
                }
                self.puts_out_fire(who);
                return Ok(());
            }
            TurnAct::Attack | TurnAct::Help | TurnAct::Grapple | TurnAct::Shove | TurnAct::OffHand => {
                if let Some(c) = &mut self.fight {
                    c.attack_mode = None;
                }
                let aim = match act {
                    TurnAct::Attack => Aim::Attack,
                    TurnAct::Help => Aim::Help,
                    TurnAct::Grapple => Aim::Grapple,
                    TurnAct::Shove => Aim::Shove,
                    _ => Aim::OffHand,
                };
                self.set_aim(aim);
                return Ok(());
            }
            TurnAct::Magic => {
                // The spells in a window: each one it can cast now at each slot level, the others
                // greyed with the reason.
                if !self.open_fight_menu(super::menu::MenuKind::Cast, self.cast_rows(who)) {
                    return Err("No spells");
                }
                return Ok(());
            }
            TurnAct::Class => {
                // The class actions in a window (those it can't use now greyed).
                if !self.open_fight_menu(super::menu::MenuKind::Class, self.class_rows(who)) {
                    return Err("No class actions");
                }
                return Ok(());
            }
            TurnAct::Dash => {
                let speed = self.who_speed_now(who);
                self.fight.as_mut().ok_or("No fight")?.turn.dash(speed);
                say(self, "dashes");
            }
            TurnAct::Disengage => {
                self.fight.as_mut().ok_or("No fight")?.turn.disengaged = true;
                say(self, "disengages");
            }
            TurnAct::Dodge => {
                if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
                    f.dodging = true;
                }
                say(self, "dodges");
            }
            TurnAct::Ready => {
                // The choice window: the attack or a spell.
                if !self.open_fight_menu(super::menu::MenuKind::Ready, self.ready_rows(who)) {
                    return Err("Nothing to ready");
                }
                return Ok(());
            }
            TurnAct::Hide => {
                // Only out of plain sight: obscured (dim light, darkness, fog, foliage) or behind
                // three-quarters cover from every foe that could see it.
                let side = self.fight.as_ref().ok_or("No fight")?.current().side;
                let foes: Vec<Who> = self.fight.as_ref().ok_or("No fight")?.order.iter().filter(|f| f.side != side && !f.out && !f.down).map(|f| f.who).collect();
                if foes.iter().any(|f| self.sees(*f, who) == super::vision::Sight::Clear && self.cover(*f, who) < super::Cover::ThreeQuarters) {
                    return Err("Nowhere to hide here");
                }
                let ok = self.try_hide(who);
                say(self, if ok { "hides" } else { "fails to hide" });
            }
            TurnAct::Search => {
                // A Wisdom (Perception) check against each hidden foe's Stealth total (SRD 5.2.1, *Search*, *Hide*).
                let side = self.fight.as_ref().ok_or("No fight")?.current().side;
                let hidden: Vec<(Who, i32)> = self.fight.as_ref().ok_or("No fight")?.order.iter().filter(|f| f.side != side && f.hidden && !f.out).map(|f| (f.who, f.hide_total)).collect();
                // (The roll log's DC: the lowest total to reach, so a success there finds someone.)
                // (Hunter's Mark: with Advantage for its quarry, a roll of its own when others hide too.)
                let (quarry, others): (Vec<_>, Vec<_>) = hidden.into_iter().partition(|h| self.hunts(who, h.0));
                let plain = !others.is_empty() || quarry.is_empty();
                let mut hits: Vec<Who> = Vec::new();
                for (list, mode) in [(others, Mode::Normal), (quarry, Mode::Advantage)] {
                    if list.is_empty() && !(mode == Mode::Normal && plain) {
                        continue;
                    }
                    let dc = list.iter().map(|h| h.1).min().unwrap_or(HIDE_DC);
                    let roll = self.who_check_with(who, "perception", dc, false, mode).map_or(0, |r| r.total as i32);
                    hits.extend(list.into_iter().filter(|h| finds(roll, h.1)).map(|h| h.0));
                }
                for h in &hits {
                    if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(*h)) {
                        f.hidden = false;
                    }
                }
                say(self, if !hits.is_empty() { "finds a hidden foe" } else { "searches" });
            }
        }
        self.fight.as_mut().ok_or("No fight")?.turn.action = true;
        Ok(())
    }

    /// The Hide action (also Cunning Action's, Nimble Escape's): a Dexterity (Stealth) check against DC 15 (SRD 5.2.1);
    /// on a success it is hidden, its total the DC to find it. Whether it hid.
    pub(super) fn try_hide(&mut self, who: Who) -> bool {
        let total = self.who_check(who, "stealth", HIDE_DC, false).map_or(0, |r| r.total as i32);
        let ok = total >= HIDE_DC;
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.hidden = ok;
            f.hide_total = if ok { total } else { 0 };
        }
        ok
    }

    /// At the start of `who`'s turn: the hidden foes whose Stealth total its passive Perception reaches are found.
    pub(super) fn find_hidden_passively(&mut self, who: Who) {
        let Some(c) = &self.fight else { return };
        let Some(side) = c.fighter(who).map(|f| f.side) else { return };
        let passive = self.passive_of(who);
        let found: Vec<Who> = c.order.iter().filter(|f| f.side != side && f.hidden && !f.out && finds(passive + if self.hunts(who, f.who) { 5 } else { 0 }, f.hide_total)).map(|f| f.who).collect();
        if found.is_empty() {
            return;
        }
        for h in &found {
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(*h)) {
                f.hidden = false;
            }
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name} {}", crate::lang::tr_ui("finds a hidden foe")));
    }

    /// Whether `target` is the quarry `who` has marked (`Buff::Quarry`: Hunter's Mark), found with Advantage.
    fn hunts(&self, who: Who, target: Who) -> bool {
        let tag = self.who_tag(target);
        conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Quarry { mark } if *mark == tag))
    }

    /// A combatant's passive Perception: 10 + its Perception modifier (the hero's travel pace when the fight finds them
    /// moving, SRD 5.2.1: −5 running, +5 sneaking).
    pub(in crate::runtime) fn passive_of(&self, who: Who) -> i32 {
        let pace = match self.world.person.training.pace.mode("perception") {
            Some(Mode::Disadvantage) if who == Who::HERO => -5,
            Some(Mode::Advantage) if who == Who::HERO => 5,
            _ => 0,
        };
        // (What a spell adds to or takes off Perception counts here too: Enthrall's -10.)
        let spell: i32 = conditions::buffs(self.who_conditions(who)).map(|b| if let conditions::Buff::SkillBonus { skill, bonus } = b { if skill.eq_ignore_ascii_case("perception") { *bonus } else { 0 } } else { 0 }).sum();
        10 + self.check_bonus(who, "perception") as i32 + pace + spell
    }

    /// Who is surprised when a fight starts (the SRD's rule: a creature that notices no threat).
    /// `struck`: the hero's side struck first; while the hero sneaks, each party member rolls
    /// Stealth, and a foe whose passive Perception is below every roll is surprised. `ambush`:
    /// monsters started it; those the hero can't see roll Stealth, and a party member whose
    /// passive Perception is below every roll is surprised.
    pub(super) fn roll_surprise(&mut self, struck: bool, ambush: bool) {
        let Some(c) = &self.fight else { return };
        // The hero struck without sneaking: who hadn't noticed them is surprised (no roll).
        if struck && !self.sneaking() {
            let unnoticed = c.unnoticed.clone();
            let surprised: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy && f.who.npc().is_some_and(|u| unnoticed.contains(&u))).map(|f| f.who).collect();
            if surprised.is_empty() {
                return;
            }
            if let Some(c) = &mut self.fight {
                for f in c.order.iter_mut() {
                    f.surprised = surprised.contains(&f.who);
                }
            }
            let names: Vec<String> = surprised.iter().map(|w| self.who_name(*w)).collect();
            let line = format!("{}: {} {}", crate::lang::tr_ui("Unnoticed"), names.join(", "), crate::lang::tr_ui("surprised"));
            self.fight_log(line);
            return;
        }
        let (hiders, seekers): (Vec<Who>, Vec<Who>) = if struck && self.sneaking() {
            (c.order.iter().filter(|f| f.side == Side::Party).map(|f| f.who).collect(), c.order.iter().filter(|f| f.side == Side::Enemy).map(|f| f.who).collect())
        } else if ambush {
            let unseen: Vec<Who> = c.order.iter().filter(|f| f.side == Side::Enemy).map(|f| f.who).filter(|w| self.cover(Who::HERO, *w) == super::Cover::Total).collect();
            (unseen, c.order.iter().filter(|f| f.side == Side::Party).map(|f| f.who).collect())
        } else {
            return;
        };
        // (Everyone of the hiding side must stay unnoticed: some in plain sight spoil it.)
        if hiders.is_empty() || (ambush && hiders.len() < c.order.iter().filter(|f| f.side == Side::Enemy).count()) {
            return;
        }
        // (A sneaking hero keeps the Stealth roll made when the sneaking began.)
        let kept = if struck && self.sneaking() && self.combat.sneak_roll > 0 { Some(self.combat.sneak_roll) } else { None };
        let mut n = 0;
        let rolls: Vec<(Who, i32)> = hiders
            .iter()
            .map(|w| match (w, kept) {
                (&Who::HERO, Some(r)) => (*w, r),
                _ => {
                    n += 1;
                    (*w, self.who_check(*w, "stealth", 0, false).map_or(0, |r| r.total as i32))
                }
            })
            .collect();
        let lowest = rolls.iter().map(|r| r.1).min().unwrap_or(0);
        // (The Stealth rolls have no DC of their own: plain rolls in the log.)
        let len = self.world.dice.rolls.len();
        for r in self.world.dice.rolls.iter_mut().skip(len.saturating_sub(n)) {
            (r.success, r.dc) = (None, 0);
        }
        // (A seeker notices a hider whose Stealth its passive Perception reaches: −5 when it sees
        // the hider only dimly; one it can't see at all it doesn't notice.)
        let notices = |g: &Game, s: Who, h: Who, roll: i32| match g.sees(s, h) {
            super::vision::Sight::Clear => g.passive_of(s) >= roll,
            super::vision::Sight::Dim(_) => g.passive_of(s) - 5 >= roll,
            super::vision::Sight::Unseen(_) => false,
        };
        let all = seekers.len();
        let surprised: Vec<Who> = seekers.into_iter().filter(|s| !rolls.iter().any(|(h, r)| notices(self, *s, *h, *r))).collect();
        // (A sneaking hero no one noticed is still hidden: their first attack has advantage.)
        let unseen = struck && kept.is_some() && surprised.len() == all;
        if let Some(c) = &mut self.fight {
            for f in c.order.iter_mut() {
                f.surprised = surprised.contains(&f.who);
                if unseen && f.who == Who::HERO {
                    f.hidden = true;
                    f.hide_total = kept.unwrap_or(0);
                }
            }
        }
        let names: Vec<String> = surprised.iter().map(|w| self.who_name(*w)).collect();
        let line = format!("{} {lowest}: {}", crate::lang::tr_ui("Stealth"), if names.is_empty() { crate::lang::tr_ui("no one is surprised").into_owned() } else { format!("{} {}", names.join(", "), crate::lang::tr_ui("surprised")) });
        self.fight_log(line);
    }

    /// The cursor's aim, and the cursor onto the nearest fitting target.
    pub(super) fn set_aim(&mut self, aim: Aim) {
        let Some(who) = self.fight.as_ref().map(|c| c.current().who) else { return };
        let Some(side) = self.fight.as_ref().map(|c| c.current().side) else { return };
        let here = self.who_tile(who);
        let feature = match &aim {
            Aim::Feature(id) => self.class_acts(who).into_iter().find(|a| a.id == *id).map(|a| self.act_target(&a)),
            _ => None,
        };
        let allies = matches!(feature, Some(crate::classes::ActTarget::Ally { .. }));
        // (A class action used on itself: the cursor on the user.)
        if matches!(feature, Some(crate::classes::ActTarget::Myself | crate::classes::ActTarget::Tile { .. })) {
            // (Thieves' tools: on the lock or trap in reach.)
            let tools = matches!(&aim, Aim::Feature(id) if self.class_acts(who).iter().any(|a| a.id == *id && a.effect == crate::classes::ActEffect::Tools));
            let at = tools.then(|| self.tools_tile(who)).flatten().unwrap_or(here);
            let Some(c) = self.fight.as_mut() else { return };
            c.aim = aim;
            c.cursor = at;
            return;
        }
        let near = self.fight.as_ref().and_then(|c| c.order.iter().filter(|f| !f.out && f.who != who && (f.side == side) == allies && !self.parted(who, f.who)).map(|f| self.who_tile(f.who)).min_by_key(|t| t.0.abs_diff(here.0).max(t.1.abs_diff(here.1))));
        // (Help: an ally next to it who needs it, down or to be shaken awake, before a foe.)
        let needs = |f: &&super::Fighter| f.side == side && f.who != who && !f.out && self.who_dist(who, f.who) <= 1 && ((f.down && !f.saves.stable) || self.shakeable(f.who).is_some());
        let near = if aim == Aim::Help { self.fight.as_ref().and_then(|c| c.order.iter().find(needs)).map(|f| self.who_tile(f.who)).or(near) } else { near };
        let Some(c) = self.fight.as_mut() else { return };
        c.aim = aim;
        if let Some(t) = near {
            c.cursor = t;
        }
    }

    /// The fighter standing on tile `t`; one out of the world (Banishment) or inside a creature stands nowhere, but on its own turn.
    pub(in crate::runtime) fn who_at(&self, t: TilePos) -> Option<Who> {
        let c = self.fight.as_ref()?;
        let me = c.current().who;
        // (Inside a creature: that one, but for what one does for oneself.)
        if let Some(by) = self.swallower(me).filter(|b| self.who_space(*b).contains(&t)) {
            let own = match &c.aim {
                Aim::Cast(id, _) => self.project.db.spell(id).is_some_and(|d| !d.in_mode(self.resolving.mode).offensive()),
                Aim::Feature(id) => self.class_acts(me).iter().find(|a| a.id == *id).is_some_and(|a| matches!(self.act_target(a), crate::classes::ActTarget::Ally { .. } | crate::classes::ActTarget::Myself)),
                _ => false,
            };
            return Some(if own { me } else { by });
        }
        c.order.iter().filter(|f| !f.out).map(|f| f.who).find(|w| self.who_space(*w).contains(&t) && (*w == me || !self.apart(*w)))
    }

    /// Does the targeted act `aim` on `target`; Ok once done (the action spent).
    pub(super) fn act_on(&mut self, aim: &Aim, target: Who) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let me = c.current().clone();
        let foe = c.fighter(target).is_some_and(|f| f.side != me.side);
        let dist = self.who_dist(me.who, target);
        // (A friend it would strike: asked first, nothing is done yet.)
        if !foe {
            if let Asked::Open = self.ask_before(aim, Some(target), self.who_tile(target)) {
                return Ok(());
            }
        }
        match aim {
            Aim::Move => Err("Choose an action"),
            Aim::Attack => {
                self.act_ready(TurnAct::Attack)?;
                if !foe {
                    return Err("Not a foe");
                }
                // The first attack that reaches (melee next to the target, else a shot); a weapon
                // that can be thrown only when Attack › Throw chose it.
                let throw = self.fight.as_ref().is_some_and(|c| c.attack_mode == Some(true));
                let mut specs = if throw { self.attack_specs(me.who) } else { self.plain_specs(me.who) };
                specs.retain(|s| !throw || s.thrown);
                // (Those its Multiattack still has: any other takes the whole action, before them.)
                if specs.iter().any(|s| self.attack_fits(me.who, s)) {
                    specs.retain(|s| self.attack_fits(me.who, s));
                }
                let spec = specs.iter().filter(|s| self.can_attack(me.who, target, s).is_ok()).min_by_key(|s| (!self.attack_named(me.who, s), if dist <= 1 { s.ranged as i32 } else { !s.ranged as i32 })).cloned();
                let Some(spec) = spec else { return Err(specs.first().map_or("No attack", |s| self.can_attack(me.who, target, s).err().unwrap_or("Out of reach"))) };
                if !self.pay_ammo(me.who, &spec) {
                    return Err("Out of ammunition");
                }
                // (With a light weapon in the right hand: the off-hand's bonus attack may follow,
                // also after this one throws it.)
                let light = !spec.ranged || spec.thrown;
                let light = light && self.hand_light(me.who, false);
                self.make_attack(me.who, target, &spec);
                self.attack_spent(me.who, &spec);
                let c = self.fight.as_mut().ok_or("No fight")?;
                c.attack_mode = None;
                c.turn.light |= light;
                // (A loading weapon: one attack with it per action; a net takes one of its attacks, SRD 5.2.1.)
                if spec.loading {
                    c.turn.attacks_left = 0;
                }
                Ok(())
            }
            Aim::OffHand => {
                self.act_ready(TurnAct::OffHand)?;
                if !foe {
                    return Err("Not a foe");
                }
                // A strike next to the target, else a throw (a thrown light weapon); `turn offhand
                // NAME throw|strike` chooses.
                let mode = self.fight.as_ref().and_then(|c| c.attack_mode);
                let specs: Vec<_> = self.offhand_specs(me.who).into_iter().filter(|s| mode.is_none_or(|throw| s.thrown == throw)).collect();
                let spec = specs.iter().filter(|s| self.can_attack(me.who, target, s).is_ok()).min_by_key(|s| if dist <= 1 { s.ranged as i32 } else { !s.ranged as i32 }).cloned();
                let Some(spec) = spec else { return Err(specs.first().map_or("No off-hand weapon", |s| self.can_attack(me.who, target, s).err().unwrap_or("Out of reach"))) };
                // (Nick: part of the Attack action, the bonus action kept; once a turn.)
                let nick = self.nick_ready(me.who) && self.once(me.who, "nick");
                if nick {
                    let name = self.who_name(me.who);
                    self.fight_log(format!("{name}: {}", crate::runtime::mastery::mastery_name(crate::defs::Mastery::Nick)));
                }
                self.make_attack(me.who, target, &spec);
                let c = self.fight.as_mut().ok_or("No fight")?;
                c.attack_mode = None;
                if !nick {
                    c.turn.bonus = true;
                }
                Ok(())
            }
            Aim::Help => {
                if self.fight.as_ref().ok_or("No fight")?.turn.action {
                    return Err("Action used");
                }
                // An ally at 0 HP next to it: first aid (a healer's kit, else Medicine DC 10).
                let down = self.fight.as_ref().ok_or("No fight")?.fighter(target).is_some_and(|f| f.down && !f.saves.stable);
                if !foe && down && dist <= 1 {
                    self.first_aid(me.who, target);
                    self.fight.as_mut().ok_or("No fight")?.turn.action = true;
                    return Ok(());
                }
                // (An ally asleep or spellbound next to it: shaken out of it; SRD 5.2.1, Sleep, Hypnotic Pattern.)
                if let Some(a) = self.shakeable(target).filter(|_| !foe && dist <= 1 && target != me.who) {
                    self.fight.as_mut().ok_or("No fight")?.turn.action = true;
                    self.shake(me.who, target, &a);
                    return Ok(());
                }
                if !foe || dist > 1 {
                    return Err("Help against a foe next to you");
                }
                let name = self.who_name(me.who);
                let c = self.fight.as_mut().ok_or("No fight")?;
                c.helped.push(target);
                c.turn.action = true;
                c.log(format!("{name}: {}", crate::lang::tr_ui("helps")));
                Ok(())
            }
            Aim::Grapple | Aim::Shove => {
                // Grapple on the one it holds: lets go (free).
                if *aim == Aim::Grapple && self.fight.as_ref().ok_or("No fight")?.fighter(me.who).is_some_and(|f| f.grappling == Some(target)) {
                    self.release_grapple(me.who);
                    return Ok(());
                }
                // (SRD 5.2.1: an Unarmed Strike's option, one attack of the Attack action: it takes the action, or one
                // of its attacks left after Extra Attack's or Multiattack's first.)
                let t = &self.fight.as_ref().ok_or("No fight")?.turn;
                if t.action && !(t.begun && t.attacks_left > 0) {
                    return Err("Action used");
                }
                if !foe || dist > 1 {
                    return Err("Out of reach");
                }
                // At most one size larger than the grappler or shover.
                if !crate::srd::combat::can_grapple(self.who_size(me.who), self.who_size(target)) {
                    return Err("Too big");
                }
                // (One Grapple per Hand: a hand free to grab it.)
                if *aim == Aim::Grapple && !self.has_free_hand(me.who) {
                    return Err("No free hand");
                }
                // The target's Strength or Dexterity saving throw (its better one) against 8 + STR + proficiency.
                let dc = self.unarmed_dc(me.who);
                let ability = self.better_save(target, &["str", "dex"]);
                self.forces_save(me.who, target);
                let saved = self.who_check(target, ability, dc, true).is_some_and(|r| r.success == Some(true));
                let c = self.fight.as_mut().ok_or("No fight")?;
                // (One attack of the action; a Multiattack that names its attacks has none to give: the whole action.)
                c.turn.used(crate::srd::MultiUse::Attack(""));
                c.turn.attacked = true;
                let name = self.who_name(me.who);
                if saved {
                    self.fight_log(format!("{name}: {}", crate::lang::tr_ui("fails")));
                    return Ok(());
                }
                if *aim == Aim::Grapple {
                    let tag = self.who_tag(me.who);
                    if let Some(l) = self.who_conditions_mut(target) {
                        conditions::apply(l, &ConditionSpec::new(Condition::Grappled, 0.0));
                        // (The escape DC is the same: SRD 5.2.1, *Grappling*.)
                        conditions::set_origin(l, Condition::Grappled, &tag, dc);
                    }
                    if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(me.who)) {
                        f.grappling = Some(target);
                    }
                    // (Dragging it: the rest of the turn at the speed it has now.)
                    self.refresh_turn_speed(me.who);
                    self.fight_log(format!("{name}: {}", crate::lang::tr_ui("grapples")));
                } else {
                    let push = self.fight.as_ref().is_some_and(|c| c.shove_push);
                    if push {
                        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("shoves")));
                        // (Over a chasm's edge: the save against the shove's DC.)
                        self.push_away(me.who, target, crate::runtime::chasms::Edge::Dc(dc));
                    } else {
                        if let Some(l) = self.who_conditions_mut(target) {
                            conditions::apply(l, &ConditionSpec::new(Condition::Prone, 0.0));
                        }
                        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("knocks prone")));
                    }
                }
                Ok(())
            }
            Aim::Cast(spell, slot) => {
                let scroll = self.fight.as_ref().and_then(|c| c.scroll.clone()).is_some_and(|s| s == *spell);
                let _ = (foe, dist);
                if scroll {
                    let t = self.who_tile(target);
                    if let Some(c) = &mut self.fight {
                        c.cursor = t;
                    }
                    return self.confirm_spell(spell, *slot);
                }
                self.cast_spell_in_fight(spell, *slot, super::CastAt::On(target), false)
            }
            Aim::Feature(id) => self.use_class_act(id, target),
        }
    }

    /// The DC of `who`'s Unarmed Strike's Grapple and Shove, and of escaping its grapple: 8 + its Strength modifier + its
    /// proficiency bonus (SRD 5.2.1, *Unarmed Strike*).
    pub(super) fn unarmed_dc(&self, who: Who) -> i32 {
        unarmed_dc(self.who_mod(who, crate::srd::Ability::Str), self.who_prof(who))
    }

    /// Of the saving throws `abilities` (`str`, `dex`), the one `who` is best at (the target chooses: SRD 5.2.1).
    pub(super) fn better_save(&self, who: Who, abilities: &[&'static str]) -> &'static str {
        abilities.iter().copied().max_by_key(|a| self.save_bonus(who, a)).unwrap_or("str")
    }

    /// A saving throw's modifier for `who` (`dex`), without rolling.
    pub(super) fn save_bonus(&self, who: Who, ability: &str) -> i64 {
        crate::srd::Spec::parse(ability, true).map_or(0, |s| self.modifier_of(who, &s))
    }

    /// What `who` adds to a roll of `spec`: the hero from his own scores and training, anyone else from its stat block.
    fn modifier_of(&self, who: Who, spec: &crate::srd::Spec) -> i64 {
        if who == Who::HERO {
            return spec.modifier(&self.world.roller());
        }
        let Some(block) = self.who_block(who) else { return 0 };
        let profs: std::collections::BTreeSet<String> = block.proficiencies.iter().map(|p| crate::srd::abilities::proficiency_id(p)).collect();
        spec.modifier(&crate::srd::check::Roller { abilities: &block.abilities, proficiencies: &profs, level: block.proficiency_level(), training: None })
    }

    /// Whether `who` has a hand free to grapple with: nothing in its left hand, or nothing in its right.
    pub(super) fn has_free_hand(&self, who: Who) -> bool {
        let right = !self.in_own_shape(who) && self.worn(who, crate::defs::EquipSlot::Weapon).is_some();
        self.offhand_item(who).is_none() || !right
    }

    /// Shoves `target` one tile away from `from` (when that tile is free). A chasm's edge there
    /// (not for a flier): it stops on its tile, and `edge` says what then (the save to catch the
    /// edge, `chasms.rs`). False when it didn't move (the way blocked, caught at the edge, fallen).
    pub(super) fn push_away(&mut self, from: Who, target: Who, edge: crate::runtime::chasms::Edge) -> bool {
        let (a, t) = (self.who_tile(from), self.who_tile(target));
        let to = (t.0 + (t.0 - a.0).signum(), t.1 + (t.1 - a.1).signum());
        // (Its whole space must be free there: walls, and anyone else; a flier is pushed over low ground.)
        let n = self.space_n(target);
        let fly = self.who_flies(target);
        if !fly {
            if let Some(c) = self.chasm_in_space(to, n) {
                self.pushed_to_chasm(target, t, c, edge);
                return false;
            }
        }
        let Some((space, false)) = self.space_for(to, n, fly) else { return false };
        if self.fighter_tiles(target).iter().any(|(_, _, p)| space.contains(p)) {
            return false;
        }
        let was = self.who_space(target);
        let p = if n > 1 { self.space_feet(crate::srd::combat::space_anchor(to, n), n) } else { feet_spot(to, self.ts()) };
        match self.who_index(target) {
            None => self.player_mut().pos = p,
            Some(i) => {
                self.loaded.entities[i].body.pos = p;
                self.occupy(i);
            }
        }
        self.areas_on_way(target, &[was, space], false);
        true
    }

    /// A check's modifier for `who` (`athletics`: its STR and proficiency), without rolling.
    pub(in crate::runtime) fn check_bonus(&self, who: Who, what: &str) -> i64 {
        crate::srd::Spec::parse(what, false).map_or(0, |s| self.modifier_of(who, &s))
    }

    /// What holds `who`: a grapple, a restraint or whatever else has an escape DC (a monster's hit, a net, an Unarmed Strike's
    /// grapple, a cloaker over its head), or an older grapple by a fighter without one (DC 0: its grappler's DC is worked out); the condition,
    /// the DC and who holds it.
    pub(super) fn escape_dc(&self, who: Who) -> Option<(Condition, i32, String)> {
        self.who_conditions(who)
            .iter()
            .find(|a| a.condition.is_some() && (a.escape > 0 || (a.condition == Some(Condition::Grappled) && !a.by.is_empty())))
            .map(|a| (a.condition.unwrap(), a.escape, a.by.clone()))
    }

    /// The size of a combatant: the hero's race's, a stat block's (Medium when unknown).
    pub(super) fn who_size(&self, who: Who) -> crate::srd::Size {
        match who {
            Who::HERO if self.world.hero.shape.is_none() => self.player_race().and_then(|r| crate::srd::Size::parse(&r.size_of(&self.world.person.choices))).unwrap_or_default(),
            w => self.who_block(w).map_or(crate::srd::Size::Medium, |b| b.size),
        }
    }

    /// `who` lets go of the creature it grapples (free).
    pub(super) fn release_grapple(&mut self, who: Who) {
        let Some(held) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)).and_then(|f| f.grappling.take()) else { return };
        let tag = self.who_tag(who);
        if let Some(l) = self.who_conditions_mut(held) {
            if conditions::origin_of(l, Condition::Grappled) == tag {
                conditions::end_grapple(l);
            }
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name} {}", crate::lang::tr_ui("lets go")));
        self.refresh_turn_speed(who);
    }

    /// The current turn's speed after it changed mid-turn (a grapple taken or let go).
    pub(super) fn refresh_turn_speed(&mut self, who: Who) {
        let speed = self.who_speed(who);
        if let Some(c) = self.fight.as_mut().filter(|c| c.current().who == who) {
            c.turn.speed = if c.turn.rooted { 0 } else { speed };
        }
    }

    /// The Escape action: Athletics or Acrobatics (the better one) against the escape DC; the
    /// grapple or restraint ends on a success.
    pub(super) fn escape(&mut self, who: Who) {
        let Some((c, dc, by)) = self.escape_dc(who) else { return };
        // (What holds it is a spell's, Entangle's plants: a Strength (Athletics) check, and free of it, of all the spell does to it.)
        let spell = self.who_conditions(who).iter().find(|a| a.condition == Some(c)).map(|a| a.source.clone()).filter(|s| s.contains('@') && !s.starts_with(conditions::ACTION) && !s.starts_with("act:"));
        // (A cloaker is torn off by strength alone; from a grapple one may slip too.)
        let slips = matches!(c, Condition::Grappled | Condition::Restrained) && spell.is_none();
        let skill = if slips && self.check_bonus(who, "acrobatics") > self.check_bonus(who, "athletics") { "acrobatics" } else { "athletics" };
        let name = self.who_name(who);
        let holder = self.who_of_tag(&by);
        // (No DC kept: the grappler's Unarmed Strike DC, SRD 5.2.1.)
        let dc = if dc > 0 { dc } else { holder.map_or(10, |h| self.unarmed_dc(h)) };
        let ok = self.who_check(who, skill, dc, false).is_some_and(|r| r.success == Some(true));
        if ok {
            if let Some(l) = self.who_conditions_mut(who) {
                // (Free of a grapple, of what held only as long too; out of what engulfed it, of all of it.)
                if c == Condition::Grappled {
                    conditions::end_grapple(l);
                } else {
                    let source = l.iter().find(|a| a.condition == Some(c)).map(|a| a.source.clone()).filter(|s| s.starts_with(conditions::ACTION));
                    conditions::remove(l, c);
                    conditions::remove_source(l, &source.or(spell).unwrap_or_default());
                }
            }
            if let Some(f) = holder.and_then(|h| self.fight.as_mut().and_then(|f| f.fighter_mut(h))) {
                if f.grappling == Some(who) {
                    f.grappling = None;
                }
            }
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("escapes")));
        } else {
            self.fight_log(format!("{name} {}", crate::lang::tr_ui("can't escape")));
        }
    }

    /// `who`, on fire, takes its action to drop to the ground and roll (SRD 5.2.1, *Burning*): it is prone and the fire is out.
    pub(super) fn puts_out_fire(&mut self, who: Who) {
        self.fire_out(who);
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &ConditionSpec::new(Condition::Prone, 0.0));
        }
        if let Some(c) = &mut self.fight {
            c.turn.action = true;
        }
        self.fight_log(format!("{} {}", self.who_name(who), crate::lang::tr_ui("rolls on the ground and puts out the fire")));
    }

    /// The fire on `who` is out (`Buff::Burning`).
    fn fire_out(&mut self, who: Who) {
        if let Some(l) = self.who_conditions_mut(who) {
            l.retain(|a| a.buff != Some(conditions::Buff::Burning));
        }
    }

    /// Everyone on fire (`Buff::Burning`): on this map, and the party.
    fn creatures_on_fire(&self) -> Vec<Who> {
        let on = |l: &[conditions::ActiveCondition]| conditions::burning(l);
        let mut who: Vec<Who> = self.loaded.entities.iter().filter(|e| on(&e.person.own_effects)).map(|e| e.who()).collect();
        who.extend(self.world.party.members.iter().filter(|m| on(&m.sheet.effects)).map(|m| Who::of(super::super::companions::member_uid(m))));
        who.extend(on(&self.world.hero.effects).then_some(Who::HERO));
        who
    }

    fn say_doused(&mut self, w: Who, why: &'static str) {
        let line = format!("{}: {}", self.who_name(w), crate::lang::tr_ui(why));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
    }

    /// Water falls on the creatures that are `wet`: the fires on them go out.
    pub(in crate::runtime) fn douse_creatures(&mut self, wet: impl Fn(&Game, Who) -> bool) {
        for w in self.creatures_on_fire() {
            if wet(self, w) {
                self.fire_out(w);
                self.say_doused(w, "the water puts out the fire");
            }
        }
    }

    /// Rain falls on `who`, whose fire has just burnt it as its turn began: it is out.
    pub(super) fn rain_on(&mut self, who: Who) {
        if self.rained_on() && conditions::burning(self.who_conditions(who)) {
            self.fire_out(who);
            self.say_doused(who, "the rain puts out the fire");
        }
    }

    /// Fires that go out by themselves: on whoever is immune to fire (it never caught) and, said, on whoever stands in water. Outside a
    /// fight the others beat theirs out within a round.
    pub(in crate::runtime) fn douse_fires(&mut self) {
        for w in self.creatures_on_fire() {
            let wet = self.in_water(w);
            if wet || self.fight_defenses(w).apply(100, Some(crate::srd::DamageType::Fire)) == 0 {
                self.fire_out(w);
                if wet {
                    self.say_doused(w, "the water puts out the fire");
                }
            } else if self.fight.is_none() {
                for a in self.who_conditions_mut(w).into_iter().flatten().filter(|a| a.buff == Some(conditions::Buff::Burning) && a.remaining.is_none()) {
                    a.remaining = Some(conditions::ROUND);
                }
            }
        }
    }

    /// What another creature's action next to `target` can end on it (`ActiveCondition::shaken`): one it can't act for first.
    pub(super) fn shakeable(&self, target: Who) -> Option<conditions::ActiveCondition> {
        let list = self.who_conditions(target);
        let idle = |a: &conditions::ActiveCondition| !conditions::can_act(std::slice::from_ref(a));
        list.iter().filter(|a| a.shaken && a.condition.is_some()).max_by_key(|a| idle(a)).cloned()
    }

    /// The AI's `who` shakes an ally out of what keeps it from acting: one next to it, else it walks to one it reaches this
    /// turn (its action must be free; a beast wouldn't think of it). True when it did something.
    pub(super) fn ai_shake_step(&mut self, who: Who, side: super::Side) -> bool {
        let Some(c) = &self.fight else { return false };
        if c.turn.action || c.turn.attacked || self.who_abilities(who).score(crate::srd::Ability::Int) < 4 {
            return false;
        }
        let walked = c.turn.ai_walked;
        let held: Vec<Who> = c.order.iter().filter(|f| f.side == side && f.who != who && !f.out && !f.down).map(|f| f.who).filter(|w| !conditions::can_act(self.who_conditions(*w)) && self.shakeable(*w).is_some()).collect();
        let Some(ally) = held.into_iter().min_by_key(|w| self.who_dist(who, *w)) else { return false };
        if self.who_dist(who, ally) <= 1 {
            return self.act_on(&Aim::Help, ally).is_ok();
        }
        if walked {
            return false;
        }
        let (reach, here) = (self.reachable(who), self.who_tile(who));
        let at = self.who_space(ally);
        let next = |t: &TilePos| at.iter().any(|p| p.0.abs_diff(t.0).max(p.1.abs_diff(t.1)) <= 1);
        let Some(goal) = reach.keys().copied().filter(next).min_by_key(|t| reach[t].0) else { return false };
        let path = Self::path_to(&reach, here, goal);
        if path.is_empty() {
            return false;
        }
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
        }
        self.walk(path);
        true
    }

    /// `who` shakes `target` out of what holds its mind or its sleep (Sleep, Hypnotic Pattern), or tears off what clings to it
    /// (a cloaker: a Strength (Athletics) check against the escape DC).
    fn shake(&mut self, who: Who, target: Who, a: &conditions::ActiveCondition) {
        let (name, tname) = (self.who_name(who), self.who_name(target));
        let say = |s: &str| crate::lang::tr_ui(s).replacen("{}", &name, 1).replacen("{}", &tname, 1);
        if a.escape > 0 && !self.who_check(who, "athletics", a.escape, false).is_some_and(|r| r.success == Some(true)) {
            self.fight_log(say("{} can't free {}"));
            return;
        }
        // (A sleeper is woken, still poisoned by what put it to sleep.)
        let sleeps = a.condition == Some(Condition::Unconscious);
        if let Some(l) = self.who_conditions_mut(target) {
            l.retain(|x| x.source != a.source || (sleeps && x.condition != Some(Condition::Unconscious)));
        }
        self.fight_log(if a.escape > 0 { say("{} frees {}") } else if sleeps { say("{} shakes {} awake") } else { say("{} shakes {} out of it") });
    }

    /// First aid for a fighter at 0 HP: a healer's kit the helper carries (the hero's inventory, a party member's own
    /// bag) makes it stable (a use spent), else a Medicine check (DC 10) does on a success.
    pub(super) fn first_aid(&mut self, who: Who, target: Who) {
        let name = self.who_name(who);
        if self.in_party(who) {
            let kit = self.bag_ids(who).into_iter().find(|id| self.project.db.item(id).is_some_and(|d| d.srd == "healers-kit" && d.max_charges() > 0) && self.charges_left(who, id).unwrap_or(0) > 0);
            if let Some(kit) = kit {
                if self.spend_charges(who, &kit, 1).is_ok() {
                    let what = self.project.db.item(&kit).map_or(kit.clone(), |d| crate::lang::tr(&d.name));
                    self.stabilize(target, &format!("{name}: {what}"));
                    return;
                }
            }
        }
        let ok = self.who_check(who, "medicine", 10, false).is_some_and(|r| r.success == Some(true));
        if ok {
            self.stabilize(target, &format!("{name}: {}", crate::lang::tr_ui("Medicine")));
        } else {
            self.say_of_fallen(format!("{name}: {} {}", crate::lang::tr_ui("Medicine"), crate::lang::tr_ui("failed")));
        }
    }

    /// A healing potion `who` carries, to drink or give as a Bonus Action (SRD 5.2.1, *Potion of Healing*): the hero's
    /// from the inventory, a party member's from what it carries itself (where it drinks its own from too).
    pub(in crate::runtime) fn potion_of(&self, who: Who) -> Option<String> {
        self.bag_ids(who).into_iter().find(|id| self.project.db.item(id).is_some_and(crate::runtime::drunk_as_bonus) && self.heals(id))
    }

    /// An ally of `who` at 0 HP within 5 feet that it could give a potion to now, the dying before the stable ones
    /// (None: none, or no potion or Bonus Action left).
    pub(in crate::runtime) fn potion_patient(&self, who: Who) -> Option<Who> {
        let c = self.fight.as_ref()?;
        if c.current().who != who || c.turn.bonus || self.potion_of(who).is_none() {
            return None;
        }
        let side = c.fighter(who)?.side;
        c.order.iter().filter(|f| f.side == side && f.who != who && f.down && !f.out && self.who_dist(who, f.who) <= 1).min_by_key(|f| f.saves.stable).map(|f| f.who)
    }

    /// `giver` gives a healing potion it carries to `ally`, an ally at 0 HP within 5 feet: its Bonus Action (SRD 5.2.1,
    /// *Potion of Healing*: drunk or administered to another creature within 5 feet as a Bonus Action). The potion heals
    /// the ally, who gets up.
    pub(in crate::runtime) fn give_potion(&mut self, giver: Who, ally: Who) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        if c.current().who != giver {
            return Err("Not your turn");
        }
        if c.turn.bonus {
            return Err("Bonus action used");
        }
        let side = c.current().side;
        if ally == giver || !c.fighter(ally).is_some_and(|f| f.side == side && f.down && !f.out) {
            return Err("Not an ally at 0 HP");
        }
        if self.who_dist(giver, ally) > 1 {
            return Err("Too far away");
        }
        let item = self.potion_of(giver).ok_or("No healing potion")?;
        self.fight.as_mut().ok_or("No fight")?.turn.bonus = true;
        let what = self.project.db.item(&item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
        let line = crate::lang::tr_ui("{} gives {} to {}.").replacen("{}", &self.who_name(giver), 1).replacen("{}", &what, 1).replacen("{}", &self.who_name(ally), 1);
        self.fight_log(line);
        self.potion_on(&item, giver, ally);
        Ok(())
    }

    /// In a fight, on its turn and with its Bonus Action free: `who` (a fighter played by the AI) drinks a
    /// healing potion it carries when its hit points are below [`DRINK_BELOW`] of its maximum (SRD 5.2.1,
    /// *Potion of Healing*). Whether it did.
    pub(in crate::runtime) fn drink_potion_if_low(&mut self, who: Who) -> bool {
        let Some(c) = &self.fight else { return false };
        if c.current().who != who || c.turn.bonus {
            return false;
        }
        let (hp, max) = self.who_hp(who);
        if max <= 0 || hp <= 0 || hp as f32 >= DRINK_BELOW * max as f32 {
            return false;
        }
        let Some(item) = self.potion_of(who) else { return false };
        if let Some(c) = &mut self.fight {
            c.turn.bonus = true;
        }
        let what = self.project.db.item(&item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
        let line = crate::lang::tr_ui("{} drinks {}.").replacen("{}", &self.who_name(who), 1).replacen("{}", &what, 1);
        self.fight_log(line);
        self.potion_on(&item, who, who);
        true
    }

    /// A fighter at 0 HP becomes stable: no more death saves (Spare the Dying, first aid).
    pub(super) fn stabilize(&mut self, target: Who, how: &str) {
        let tname = self.who_name(target);
        let Some(saves) = self.saves_of(target) else { return };
        saves.stable = true;
        let line = if how.is_empty() { format!("{tname} {}", crate::lang::tr_ui("is stable")) } else { format!("{how}: {tname} {}", crate::lang::tr_ui("is stable")) };
        self.say_of_fallen(line);
    }

    /// Ammunition for a ranged attack of the hero, or of a party member whose weapon in hand shoots it (from its own
    /// ammunition slot and bag, 0.44; a character's own weapon of its stat block needs none). `false` = none left.
    pub(in crate::runtime) fn pay_ammo(&mut self, who: Who, spec: &super::AttackSpec) -> bool {
        if !spec.ranged || spec.thrown {
            return true;
        }
        match who {
            Who::HERO => {
                let Some(r) = self.attack_weapon().ranged else { return true };
                if r.ammo.is_empty() {
                    return true;
                }
                self.spend_ammo(who, &r.ammo)
            }
            _ => match self.member_ammo_kind(who) {
                Some(ammo) => self.spend_ammo(who, &ammo),
                None => true,
            },
        }
    }

    /// The ammunition a party member's weapon in hand shoots ; None for a weapon that shoots
    /// none, a beast's shape, or anyone not in the party.
    pub(in crate::runtime) fn member_ammo_kind(&self, who: Who) -> Option<String> {
        let i = self.who_index(who)?;
        let e = &self.loaded.entities[i];
        if e.companion.is_none() || e.shape.is_some() || self.member_shape(who).is_some() {
            return None;
        }
        let ammo = self.project.db.item(self.worn(who, crate::defs::EquipSlot::Weapon)?)?.weapon.as_ref()?.ranged.as_ref()?.ammo.clone();
        (!ammo.is_empty()).then_some(ammo)
    }

    /// The weapon in `who`'s left hand (the hero's, a character's; none in a beast's shape).
    pub(super) fn offhand_weapon(&self, who: Who) -> Option<crate::defs::Weapon> {
        let id = self.offhand_item(who)?;
        self.project.db.item(&id).and_then(|d| d.weapon.clone())
    }

    /// The item in `who`'s left hand (a shield, a light, a second weapon).
    pub(in crate::runtime) fn offhand_item(&self, who: Who) -> Option<String> {
        let slot = crate::defs::EquipSlot::Offhand;
        // (A beast's shape holds nothing: a Wild Shape stands in the record, another's shape on its entity.)
        let shaped = self.sheet(who).is_some_and(|s| s.shape.is_some()) || self.loaded.entities.who(who).is_none_or(|e| e.shape.is_some());
        if shaped {
            return None;
        }
        self.worn(who, slot).map(str::to_string)
    }
}

/// An Unarmed Strike's Grapple and Shove DC (SRD 5.2.1): 8 + the Strength modifier + the proficiency bonus.
pub(super) fn unarmed_dc(str_mod: i32, proficiency: i32) -> i32 {
    8 + str_mod + proficiency
}

/// The DC of the Hide action (SRD 5.2.1, *Hide*): a Dexterity (Stealth) check of 15.
pub(super) const HIDE_DC: i32 = 15;

/// Below this share of its hit points a fighter played by the AI drinks a healing potion it carries
/// ([`Game::drink_potion_if_low`]): below a third.
pub(super) const DRINK_BELOW: f32 = 1.0 / 3.0;

/// Whether a Perception total (a Search's check, or a passive score) finds a hider whose Stealth total was `hide_total`.
pub(super) fn finds(perception: i32, hide_total: i32) -> bool {
    perception >= hide_total
}

#[cfg(test)]
mod tests {
    use super::{finds, unarmed_dc, TurnAct, HIDE_DC};

    /// SRD 5.2.1, *Unarmed Strike*: 8 + STR + proficiency (a level 1 hero with STR 16: 13).
    #[test]
    fn grapple_and_shove_dc() {
        assert_eq!(unarmed_dc(3, 2), 13);
        assert_eq!(unarmed_dc(-1, 2), 9);
    }

    /// SRD 5.2.1, *Hide*: DC 15, and the hider's total is the DC to find it.
    #[test]
    fn a_hider_is_found_by_its_own_total() {
        assert_eq!(HIDE_DC, 15);
        assert!(finds(18, 18) && finds(19, 18) && !finds(17, 18));
    }

    /// Autoplay names every entry of the action bar by its id; End turn is the last entry.
    #[test]
    fn the_action_bar_parses_its_ids() {
        for a in TurnAct::BAR {
            assert_eq!(TurnAct::parse(a.id()), Some(a));
        }
        assert_eq!((TurnAct::parse("DASH"), TurnAct::parse("fly")), (Some(TurnAct::Dash), None));
        assert_eq!((TurnAct::parse("magic"), TurnAct::parse("cast")), (Some(TurnAct::Magic), Some(TurnAct::Magic)), "the Magic action, also by its old id");
        assert_eq!(TurnAct::BAR.last(), Some(&TurnAct::EndTurn));
    }
}
