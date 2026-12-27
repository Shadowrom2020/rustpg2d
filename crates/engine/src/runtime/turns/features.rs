//! Class features that act in fights: resources (rages, ki, channel divinity…) and their rests,
//! the class actions of the action bar's *Class* entry ([`crate::classes::ActEffect`]), and the
//! riders and reactions that work by themselves ([`crate::classes::FeatureEffect`]: Sneak Attack,
//! Colossus Slayer, Stunning Strike, Uncanny Dodge, Deflect Missiles, Relentless Rage, Survivor,
//! Indomitable, Retaliation, Dark One's Blessing). Reactions are taken automatically while the
//! reaction is free (a prompt comes with 0.32).

use std::collections::BTreeMap;

use super::{AttackSpec, Side, Who};
use crate::classes::{ActCost, ActEffect, ActTarget, ClassAct, ClassTraits, FeatureEffect, Recharge};
use crate::runtime::traps::ToolsJob;
use crate::runtime::Game;
use crate::srd::conditions::{self, Condition, ConditionSpec};
use crate::srd::{Ability, DamageType, Mode};

/// Rage lasts at most ten minutes (SRD 5.2.1): 100 rounds.
const RAGE_ROUNDS: u32 = 100;

/// Among the spent uses: Persistent Rage gave the rages back since the last long rest.
const RAGES_REGAINED: &str = "persistent-rage";

/// What a fighter's class features keep going in a fight (not saved).
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct ClassFx {
    /// Rounds of rage left (0 = not raging).
    pub rage: u32,
    /// It attacked this turn, or began to rage in it: the rage goes on until the end of its next turn.
    pub rage_kept: bool,
    /// It made a Frenzy attack in this rage (exhaustion when it ends).
    pub frenzied: bool,
    /// Reckless Attack until its next turn.
    pub reckless: bool,
    /// Quickened Spell: the next spell of an action this turn takes the bonus action.
    pub quicken: bool,
    /// A Bardic Inspiration die it holds (its sides; 0 = none).
    pub inspiration: u32,
    /// Sacred Weapon: the attack bonus and the rounds left.
    pub weapon_buff: (i32, u32),
    pub temp_hp: i32,
    /// The uses spent of its class's resources, for someone in no party (the hero's and the members' are kept,
    /// `CharacterState::spent`): each fight begins with all of them.
    pub spent: BTreeMap<String, i32>,
}

impl Game {
    // -------------------------------------------------------------------- who has what

    /// An ability modifier of a combatant.
    pub(in crate::runtime) fn who_mod(&self, who: Who, a: Ability) -> i32 {
        self.who_abilities(who).modifier(a)
    }

    /// A combatant's proficiency bonus.
    pub(in crate::runtime) fn who_prof(&self, who: Who) -> i32 {
        match who {
            // (The hero's by his level; a stat block's by its class levels or its challenge rating, the higher.)
            Who::HERO => crate::srd::abilities::proficiency_bonus(self.world.player_level()),
            w => self.who_block(w).map_or(2, |b| crate::srd::abilities::proficiency_bonus(b.proficiency_level().max(w.npc().and_then(|uid| self.own_class(uid)).map_or(1, |c| c.1)))),
        }
    }

    /// A feature's save DC: 8 + proficiency + `a`'s modifier.
    fn feature_dc(&self, who: Who, a: Ability) -> i32 {
        8 + self.who_prof(who) + self.who_mod(who, a)
    }

    /// The class actions a combatant has. One casting a smite spell (`SpellCast::AfterHit`) without
    /// a slot isn't an action of its own: the spell is offered right after a melee hit
    /// (Paladin's Smite, `reactions::smite_spells_of`).
    pub(in crate::runtime) fn class_acts(&self, who: Who) -> Vec<ClassAct> {
        let after_hit = |a: &ClassAct| matches!(&a.effect, ActEffect::Spell { spell, .. } if self.project.db.spell(spell).is_some_and(|d| d.casting == crate::skills::SpellCast::AfterHit));
        self.who_traits(who).map_or(Vec::new(), |t| t.acts.into_iter().filter(|a| !after_hit(a)).collect())
    }

    pub(super) fn who_rider<T>(&self, who: Who, f: impl Fn(&FeatureEffect) -> Option<T>) -> Option<T> {
        self.who_traits(who)?.rider(f)
    }

    /// Whether Steady Aim gives `who`'s next attack roll of this turn, its own, advantage.
    pub(super) fn steady(&self, who: Who) -> bool {
        self.fight.as_ref().is_some_and(|c| c.turn.steady && c.current().who == who)
    }

    /// Whether `who` can pay for using an item, or for a magic item's spell, with its bonus action now (Fast Hands).
    pub(in crate::runtime) fn utilizes_with_bonus(&self, who: Who) -> bool {
        self.fight.as_ref().is_some_and(|c| !c.turn.bonus && c.current().who == who) && self.who_rider(who, |e| (*e == FeatureEffect::BonusUtilize).then_some(())).is_some()
    }

    pub(super) fn fx(&self, who: Who) -> ClassFx {
        self.fight.as_ref().and_then(|c| c.fighter(who)).map_or(Default::default(), |f| f.fx.clone())
    }

    /// Whether `who` rages: it can't cast spells or concentrate (SRD 5.2.1, *Rage*).
    pub(in crate::runtime) fn raging(&self, who: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.fx.rage > 0)
    }

    pub(in crate::runtime) fn fx_mut(&mut self, who: Who) -> Option<&mut ClassFx> {
        self.fight.as_mut()?.fighter_mut(who).map(|f| &mut f.fx)
    }

    /// Someone's temporary hit points: the hero's and a party member's are kept (`CharacterState::temp_hp`:
    /// until used up or a long rest, also outside fights and across maps, 0.44), any other
    /// character's are its fighter's.
    pub(in crate::runtime) fn temp_hp_of(&self, who: Who) -> i32 {
        // (In a spell's shape, Polymorph: those the shape lives on.)
        if let Some(n) = self.loaded.entities.who(who).and_then(|e| e.shape.as_ref()?.temp) {
            return n;
        }
        self.sheet(who).map_or_else(|| self.fx(who).temp_hp, |s| s.temp_hp)
    }

    fn temp_hp_mut(&mut self, who: Who) -> Option<&mut i32> {
        if self.loaded.entities.who(who).and_then(|e| e.shape.as_ref()?.temp).is_some() {
            return self.loaded.entities.who_mut(who).and_then(|e| e.shape.as_mut()?.temp.as_mut());
        }
        if self.sheet(who).is_some() {
            return self.sheet_mut(who).map(|s| &mut s.temp_hp);
        }
        self.fx_mut(who).map(|x| &mut x.temp_hp)
    }

    /// `who` receives `n` temporary hit points: they don't add up, the higher number counts (SRD 5.2.1).
    pub(in crate::runtime) fn gain_temp_hp(&mut self, who: Who, n: i32) {
        if let Some(temp) = self.temp_hp_mut(who) {
            *temp = (*temp).max(n);
        }
    }

    /// Damage `n` on `who`: its temporary hit points are lost first (a spell's shape ends with them,
    /// SRD 5.2.1, *Polymorph*). Returns what is left.
    pub(in crate::runtime) fn soak_temp_hp(&mut self, who: Who, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let Some(temp) = self.temp_hp_mut(who) else { return n };
        let soak = (*temp).clamp(0, n);
        *temp -= soak;
        if *temp <= 0 {
            self.end_spell_shape(who);
        }
        n - soak
    }

    /// Whether `who` may still use its once-per-turn feature `what` this turn (and marks it used).
    pub(super) fn once(&mut self, who: Who, what: &'static str) -> bool {
        let Some(c) = &mut self.fight else { return false };
        if c.once.contains(&(who, what)) {
            return false;
        }
        c.once.push((who, what));
        true
    }

    // ----------------------------------------------------------------------- resources

    /// The uses spent of a combatant's resources (the hero's, a party member's saved ones; anyone else's in this fight).
    fn spent_of(&self, who: Who) -> BTreeMap<String, i32> {
        self.sheet(who).map_or_else(|| self.fx(who).spent, |s| s.spent.clone())
    }

    fn spent_mut(&mut self, who: Who) -> Option<&mut BTreeMap<String, i32>> {
        if self.sheet(who).is_some() {
            return self.sheet_mut(who).map(|s| &mut s.spent);
        }
        self.fx_mut(who).map(|x| &mut x.spent)
    }

    /// Uses of resource `id` left and the most (None = it has no such resource).
    pub(in crate::runtime) fn uses(&self, who: Who, id: &str) -> Option<(i32, i32)> {
        let t = self.who_traits(who)?;
        let max = t.resource_max(|c| self.project.db.class(c), id, &self.who_abilities(who))?;
        let spent = self.spent_of(who).get(id).copied().unwrap_or(0);
        Some(((max - spent).max(0), max))
    }

    pub(in crate::runtime) fn who_abilities(&self, who: Who) -> crate::srd::Abilities {
        match who {
            // (The hero has scores of their own and no stat block.)
            Who::HERO => self.world.person.abilities,
            w => self.who_block(w).map(|b| b.abilities).unwrap_or_default(),
        }
    }

    fn spend(&mut self, who: Who, id: &str, n: i32) {
        if let Some(spent) = self.spent_mut(who) {
            *spent.entry(id.to_string()).or_insert(0) += n;
        }
    }

    /// A rest gives back the resources: a short rest those that recharge on one (and Relentless
    /// Rage's count), a long rest all of them; those of `whom`, who rest (`who_rests`).
    pub(in crate::runtime) fn rest_resources(&mut self, whom: &[Who], long: bool) {
        let keep = |t: Option<ClassTraits>, m: &mut BTreeMap<String, i32>| {
            if long {
                m.clear();
            } else {
                m.retain(|id, _| id != "relentless-rage" && t.as_ref().is_none_or(|t| t.recharge(id) != Recharge::ShortRest));
                // (One use back: Channel Divinity, Wild Shape, Second Wind.)
                for (id, n) in m.iter_mut() {
                    if t.as_ref().is_some_and(|t| t.recharge(id) == Recharge::OneOnShortRest) {
                        *n -= 1;
                    }
                }
                m.retain(|_, n| *n > 0);
            }
        };
        // (Party members elsewhere: a long rest still counts for them.)
        for who in whom.iter().copied() {
            let t = self.who_traits(who);
            if let Some(s) = self.sheet_mut(who) {
                keep(t, &mut s.spent);
            }
        }
    }

    /// The hero's resources and their uses left (scripts' `resource()`).
    pub(in crate::runtime) fn hero_uses(&self) -> Vec<(String, i64)> {
        let Some(t) = self.hero_traits() else { return Vec::new() };
        t.resource_ids().into_iter().filter_map(|id| Some((id.clone(), self.uses(Who::HERO, &id)?.0 as i64))).collect()
    }

    /// `resources=` for status: `who:id:left/max` of the hero and the party on the map.
    pub(in crate::runtime) fn resources_status(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut whos = vec![Who::HERO];
        whos.extend(self.levelling_members().into_iter().map(Who::of));
        for w in whos {
            let Some(t) = self.who_traits(w) else { continue };
            let key = self.who_key(w);
            for id in t.resource_ids() {
                if let Some((left, max)) = self.uses(w, &id) {
                    out.push(format!("{key}:{id}:{left}/{max}"));
                }
            }
        }
        out
    }

    /// `class_fx=` for status: what class features keep going in the fight, `who:rage5`,
    /// `:frenzy`, `:reckless`, `:insp6`, `:sacred2`, `:steady`, `:temp7`.
    pub(in crate::runtime) fn class_fx_status(&self) -> Vec<String> {
        let Some(c) = &self.fight else { return Vec::new() };
        c.order
            .iter()
            .filter(|f| !f.out)
            .filter_map(|f| {
                let x = &f.fx;
                let mut s = String::new();
                if x.rage > 0 {
                    s += &format!(":rage{}", x.rage);
                }
                if x.frenzied {
                    s += ":frenzy";
                }
                if x.reckless {
                    s += ":reckless";
                }
                if x.inspiration > 0 {
                    s += &format!(":insp{}", x.inspiration);
                }
                if x.weapon_buff.1 > 0 {
                    s += &format!(":sacred{}", x.weapon_buff.1);
                }
                if self.steady(f.who) {
                    s += ":steady";
                }
                let temp = self.temp_hp_of(f.who);
                if temp > 0 {
                    s += &format!(":temp{temp}");
                }
                (!s.is_empty()).then(|| format!("{}{s}", self.who_key(f.who)))
            })
            .collect()
    }

    // --------------------------------------------------------------------- class actions

    /// Whether `who` can use class action `a` now, else why not.
    pub(in crate::runtime) fn class_act_ready(&self, who: Who, a: &ClassAct) -> Result<(), &'static str> {
        let Some(c) = &self.fight else { return Err("No fight") };
        let t = &c.turn;
        // Wild Shape: the hero's and a party member's the player plays (0.44); in the shape it leaves it (a bonus action).
        if matches!(a.effect, ActEffect::Shape { .. }) {
            let member = self.who_index(who).is_some_and(|i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.ai) && self.loaded.entities[i].shape.is_none());
            if who != Who::HERO && !member {
                return Err("Only the party takes shapes");
            }
            if self.in_own_shape(who) {
                return if t.bonus { Err("Bonus action used") } else { Ok(()) };
            }
        }
        match a.cost {
            ActCost::Action if t.action => return Err("Action used"),
            ActCost::Bonus if t.bonus => return Err("Bonus action used"),
            ActCost::Reaction if c.fighter(who).is_some_and(|f| !self.may_react(f)) => return Err("Reaction used"),
            _ => {}
        }
        // (A rage that would end with this turn: the Bonus Action extends it and costs no use.)
        if a.effect == ActEffect::Rage && self.rage_ends_now(who) {
            return Ok(());
        }
        if !self.has_uses(who, a) {
            return Err("No uses left");
        }
        let fx = self.fx(who);
        match &a.effect {
            ActEffect::Rage if fx.rage > 0 => Err("Already raging"),
            ActEffect::Rage if self.in_heavy_armor(who) => Err("Not in heavy armor"),
            ActEffect::Spell { .. } if fx.rage > 0 => Err("No spells while raging"),
            ActEffect::FrenzyAttack if fx.rage == 0 => Err("Only while raging"),
            ActEffect::UnarmedStrikes { .. } if !t.attacked => Err("Attack first"),
            ActEffect::Reckless if fx.reckless => Err("Already reckless"),
            ActEffect::ExtraAction if c.once.contains(&(who, "surge")) => Err("Once a turn"),
            // (Another action only helps once the first is spent.)
            ActEffect::ExtraAction if !t.action => Err("Use your action first"),
            // (Standing up spends movement, but goes nowhere.)
            ActEffect::SteadyAim if t.moved > t.stood => Err("Only before moving"),
            ActEffect::Tools => self.tools_ready(who),
            _ => Ok(()),
        }
    }

    /// Uses class action `id` of the current fighter on `target` (itself for those that need no
    /// target): the cost paid, a use of its resource spent.
    pub(super) fn use_class_act(&mut self, id: &str, target: Who) -> Result<(), &'static str> {
        self.use_class_act_at(id, target, None)
    }

    /// [`Self::use_class_act`] with the tile picked for one that aims at a tile (Misty Step: where
    /// to step; None = the target's tile).
    pub(super) fn use_class_act_at(&mut self, id: &str, target: Who, tile: Option<crate::grid::TilePos>) -> Result<(), &'static str> {
        let me = self.fight.as_ref().ok_or("No fight")?.current().clone();
        let a = self.class_acts(me.who).into_iter().find(|a| a.id == id).ok_or("No such class action")?;
        self.class_act_ready(me.who, &a)?;
        let dist = self.who_dist(me.who, target);
        let ally = self.fight.as_ref().ok_or("No fight")?.fighter(target).is_some_and(|f| f.side == me.side);
        let mut tile = tile;
        let target = match self.act_target(&a) {
            ActTarget::Myself => me.who,
            ActTarget::Tile { tiles } => {
                let tools = (a.effect == ActEffect::Tools).then(|| self.tools_tile(me.who)).flatten();
                let t = tile.or(tools).unwrap_or_else(|| self.who_tile(target));
                let here = self.who_tile(me.who);
                if t == here {
                    return Err("Choose a tile");
                }
                if t.0.abs_diff(here.0).max(t.1.abs_diff(here.1)) as i32 > tiles {
                    return Err("Out of reach");
                }
                tile = Some(t);
                me.who
            }
            ActTarget::Ally { tiles, myself } => {
                if !ally || dist > tiles || (target == me.who && !myself) {
                    return Err(if tiles <= 1 { "Touch an ally" } else { "Choose an ally in range" });
                }
                target
            }
            ActTarget::Foe { tiles } => {
                if ally || target == me.who {
                    return Err("Not a foe");
                }
                if dist > tiles {
                    return Err("Out of reach");
                }
                target
            }
        };
        // (Its animation on whom it is used.)
        if !a.anim.is_empty() {
            self.animate_on(&a.anim, target);
        }
        // (Its class's level: several classes count each its own.)
        let level = a.level.max(1) as i32;
        let name = self.who_name(me.who);
        let act_name = crate::lang::tr(&a.name);
        // Effects that can still fail spend nothing then.
        match &a.effect {
            // (The beast is chosen in a window: the use and the action are spent then.)
            ActEffect::Shape { .. } => {
                let back = self.in_own_shape(me.who);
                self.wild_shape(me.who, &a)?;
                if back {
                    if let Some(c) = &mut self.fight {
                        c.turn.bonus = true;
                    }
                }
                return Ok(());
            }
            ActEffect::HealPool => {
                let (hp, max) = self.who_hp(target);
                let pool = self.uses(me.who, &a.resource).map_or(0, |u| u.0);
                let n = (max - hp).clamp(0, pool);
                if n == 0 {
                    return Err("Not hurt");
                }
                self.combat_heal(target, n);
                self.spend(me.who, &a.resource, n - 1);
                self.fight_log(format!("{name}: {act_name} > {} +{n}", self.who_name(target)));
            }
            ActEffect::Heal { dice, per_level } => {
                let n = roll_or_zero(dice) + per_level * level;
                self.combat_heal(me.who, n);
                self.fight_log(format!("{name}: {act_name} +{n}"));
            }
            ActEffect::HealAllies { feet, per_level } => {
                let mut pool = per_level * level;
                let mut allies: Vec<Who> = self.fight.as_ref().ok_or("No fight")?.order.iter().filter(|f| f.side == me.side && !f.out).map(|f| f.who).filter(|w| self.tiles_between(me.who, *w) * 5 <= *feet as i32).collect();
                allies.sort_by_key(|w| self.who_hp(*w).0);
                let mut healed = 0;
                for w in allies {
                    let (hp, max) = self.who_hp(w);
                    let n = (max / 2 - hp).clamp(0, pool);
                    if n > 0 {
                        self.combat_heal(w, n);
                        pool -= n;
                        healed += n;
                    }
                }
                if healed == 0 {
                    return Err("No one is badly hurt");
                }
                self.fight_log(format!("{name}: {act_name} +{healed}"));
            }
            ActEffect::ExtraAction => {
                let (multi, parts) = (self.multiattack_of(me.who), self.multi_parts(me.who));
                let c = self.fight.as_mut().ok_or("No fight")?;
                c.once.push((me.who, "surge"));
                c.turn.action = false;
                c.turn.attack_anew(multi, parts);
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::SteadyAim => {
                let t = &mut self.fight.as_mut().ok_or("No fight")?.turn;
                (t.steady, t.rooted, t.speed) = (true, true, 0);
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::Tools => {
                let (job, _) = tile.and_then(|t| self.tools_jobs(me.who).into_iter().find(|j| j.1.contains(&t))).ok_or("No lock or trap in reach")?;
                self.fight_log(format!("{name}: {act_name}"));
                // (Paid first: a trap it sets off can end its turn.)
                self.pay_class_act(me.who, id);
                self.use_tools(me.who, job);
                return Ok(());
            }
            ActEffect::PickPocket => {
                let i = self.who_index(target).ok_or("Not a foe")?;
                let went = self.pick_pocket(i)?;
                self.fight_log(format!("{name}: {act_name} > {} {}", self.who_name(target), crate::lang::tr_ui(if went { "unnoticed" } else { "caught" })));
            }
            // (Raging already: a Bonus Action extends the rage, no use spent; SRD 5.2.1.)
            ActEffect::Rage if self.fx(me.who).rage > 0 => {
                self.extend_rage(me.who, &act_name);
                return Ok(());
            }
            ActEffect::Rage => {
                if let Some(fx) = self.fx_mut(me.who) {
                    (fx.rage, fx.rage_kept, fx.frenzied) = (RAGE_ROUNDS, true, false);
                }
                self.fight_log(format!("{name}: {act_name}"));
                self.begins_to_rage(me.who);
            }
            ActEffect::UnarmedStrikes { count } => {
                let spec = self.unarmed_spec(me.who);
                let mut spec = spec.ok_or("No attack")?;
                spec.flurry = matches!(a.effect, ActEffect::UnarmedStrikes { count } if count > 1);
                self.fight_log(format!("{name}: {act_name}"));
                for _ in 0..*count {
                    if self.fight.as_ref().and_then(|c| c.fighter(target)).is_none_or(|f| f.out || f.down) {
                        break;
                    }
                    self.make_attack(me.who, target, &spec);
                }
            }
            ActEffect::FrenzyAttack => {
                let spec = self.melee_spec(me.who).ok_or("No attack")?;
                self.can_attack(me.who, target, &spec)?;
                if let Some(fx) = self.fx_mut(me.who) {
                    fx.frenzied = true;
                }
                self.fight_log(format!("{name}: {act_name}"));
                self.make_attack(me.who, target, &spec);
            }
            ActEffect::Basic { act } => {
                // (Several at once: Step of the Wind's "dash,disengage".)
                for act in act.split(',').map(str::trim) {
                match act {
                    "dash" => {
                        let speed = self.who_speed_now(me.who);
                        self.fight.as_mut().ok_or("No fight")?.turn.dash(speed);
                    }
                    "disengage" => self.fight.as_mut().ok_or("No fight")?.turn.disengaged = true,
                    "dodge" => {
                        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(me.who)) {
                            f.dodging = true;
                        }
                    }
                    "hide" => {
                        self.try_hide(me.who);
                    }
                    _ => return Err("No such class action"),
                }
                }
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::GiveDie { number, .. } => {
                let die = (self.who_number(me.who, number) as u32).max(4);
                if let Some(fx) = self.fx_mut(target) {
                    fx.inspiration = die;
                }
                self.fight_log(format!("{name}: {act_name} > {} (d{die})", self.who_name(target)));
            }
            ActEffect::AreaSave { feet, save, ability, condition, rounds, types, single, destroy, until, after, up_to } => {
                let dc = self.feature_dc(me.who, *ability);
                let tiles = (*feet / 5) as i32;
                let foes: Vec<Who> = if *single {
                    vec![target]
                } else {
                    self.fight.as_ref().ok_or("No fight")?.order.iter().filter(|f| f.side != me.side && !f.out && !f.down).map(|f| f.who).filter(|w| self.tiles_between(me.who, *w) <= tiles).collect()
                };
                let mut foes: Vec<Who> = foes.into_iter().filter(|w| self.of_types(*w, types)).collect();
                // (Abjure Foes: as many as the Charisma modifier, the nearest.)
                if let Some(a) = up_to {
                    foes.sort_by_key(|w| self.tiles_between(me.who, *w));
                    foes.truncate(self.who_mod(me.who, *a).max(1) as usize);
                }
                self.fight_log(format!("{name}: {act_name} (DC {dc})"));
                let destroy_cr = if *destroy { self.who_traits(me.who).and_then(|t| t.riders.iter().filter_map(|e| if let FeatureEffect::DestroyUndead { cr } = e { Some(*cr) } else { None }).reduce(f32::max)) } else { None };
                for w in foes {
                    self.forces_save(me.who, w);
                    self.resolving.save_against = Some(*condition);
                    let rec = self.who_check(w, save.id(), dc, true);
                    self.resolving.save_against = None;
                    let saved = rec.as_ref().is_some_and(|r| r.success == Some(true));
                    let line = format!("{}: {}", self.who_name(w), Self::save_said(*save, rec.as_ref(), dc));
                    if saved {
                        self.fight_log(line);
                        continue;
                    }
                    let cr = self.who_block(w).and_then(|b| crate::srd::encounter::parse_cr(&b.cr)).unwrap_or(99.0);
                    if destroy_cr.is_some_and(|d| cr <= d + 1e-6) {
                        let wname = self.who_name(w);
                        self.fight_log(line);
                        self.fight_log(format!("{wname} {}", crate::lang::tr_ui("is destroyed")));
                        self.blamed(Some(me.who), |g| g.dies(w));
                        continue;
                    }
                    let missed_by = rec.map_or(0, |r| dc as i64 - r.total);
                    let laid = self.lay_effect(me.who, w, &Laid { condition: Some(*condition), rounds: *rounds, until: *until, escape_dc: 0, after, save: Some(*save), dc, source: &format!("act:{}", a.name), missed_by });
                    self.fight_log(if laid { format!("{line}, {}", crate::lang::tr_ui(condition.name())) } else { line });
                }
            }
            ActEffect::WeaponBuff { ability, rounds } => {
                let bonus = self.who_mod(me.who, *ability).max(1);
                if let Some(fx) = self.fx_mut(me.who) {
                    fx.weapon_buff = (bonus, *rounds);
                }
                self.fight_log(format!("{name}: {act_name} (+{bonus})"));
            }
            ActEffect::Reckless => {
                if let Some(fx) = self.fx_mut(me.who) {
                    fx.reckless = true;
                }
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::TempHp { dice, per_level } => {
                let n = roll_or_zero(dice) + per_level * level;
                self.gain_temp_hp(me.who, n);
                self.fight_log(format!("{name}: {act_name} ({n})"));
            }
            ActEffect::FlexibleCasting { points, create } => {
                let left = self.uses(me.who, points).map_or(0, |u| u.0);
                if *create {
                    let cost = |l: u32| [2, 3, 5, 6, 7][(l as usize - 1).min(4)];
                    let spent = self.slots_spent_of(me.who);
                    let level = (1..=5u32).find(|l| spent[*l as usize - 1] > 0 && cost(*l) <= left).ok_or("No slot to create")?;
                    self.recover_slot(me.who, level);
                    self.spend(me.who, points, cost(level));
                    self.fight_log(format!("{name}: {act_name} ({} {level})", crate::lang::tr_ui("slot")));
                } else {
                    if self.spent_of(me.who).get(points.as_str()).copied().unwrap_or(0) <= 0 {
                        return Err("Your points are full");
                    }
                    let slots = self.slots_left(me.who);
                    let level = (1..=9u32).find(|l| slots[*l as usize - 1] > 0).ok_or("No spell slot left")?;
                    self.spend_slot(me.who, level);
                    self.spend(me.who, points, -(level as i32).min(self.spent_of(me.who).get(points.as_str()).copied().unwrap_or(0)));
                    self.fight_log(format!("{name}: {act_name} (+{level})"));
                }
            }
            ActEffect::Quicken { points, cost } => {
                if self.uses(me.who, points).is_none_or(|u| u.0 < *cost) {
                    return Err("Not enough points");
                }
                self.spend(me.who, points, *cost);
                if let Some(fx) = self.fx_mut(me.who) {
                    fx.quicken = true;
                }
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::Boon { buff, rounds } => {
                if let Some(l) = self.who_conditions_mut(me.who) {
                    conditions::apply_buff(l, buff.clone(), (*rounds).max(1) as f32 * conditions::ROUND, &a.id);
                }
                self.fight_log(format!("{name}: {act_name}"));
            }
            ActEffect::Breath { by_level, line } => {
                let a = self.breath_action(me.who, by_level, *line).ok_or("No draconic ancestry")?;
                self.use_action(me.who, &a, super::casting::CastAt::Tile(self.who_tile(target)));
            }
            ActEffect::Spell { spell, level: slot, ability } => {
                // (In the mode chosen for it, `SpellPart::Mode`; the next spell starts at the first again.)
                let d = self.project.db.spell(spell).map(|d| d.in_mode(self.resolving.mode)).ok_or("No such spell")?;
                let slot = (*slot).max(d.level);
                let d = d.at_slot(slot);
                let at = match tile {
                    Some(t) => super::casting::CastAt::Tile(t),
                    None if d.area.is_some() => super::casting::CastAt::Tile(self.who_tile(target)),
                    None => super::casting::CastAt::On(target),
                };
                let (targets, point) = self.spell_targets(me.who, &d, slot, at)?;
                self.fight_log(format!("{name}: {act_name} ({})", crate::lang::tr(&d.name)));
                let shots = self.effects.projectiles.len();
                // (Cast with the trait's or the feat's ability, not the class's.)
                self.resolving.ability.set(*ability);
                self.resolve_spell(me.who, &d, slot, &targets, Some(point));
                self.resolving.ability.set(None);
                self.spell_impact_from(&d, crate::grid::feet_spot(point, self.ts()), shots);
                self.resolving.mode = 0;
            }
            ActEffect::Power { dice, ability, heal, save, damage_type, .. } => {
                let n = roll_or_zero(crate::skills::dice_at(dice, level as u32).unwrap_or("")) + ability.map_or(0, |x| self.who_mod(me.who, x));
                if *heal {
                    let n = n.max(1);
                    self.combat_heal(target, n);
                    self.fight_log(format!("{name}: {act_name} > {} +{n}", self.who_name(target)));
                } else {
                    let n = n.max(0);
                    let dc = self.feature_dc(me.who, ability.unwrap_or(Ability::Wis));
                    if save.is_some() {
                        self.forces_save(me.who, target);
                    }
                    let saved = save.is_some_and(|s| self.who_check(target, s.id(), dc, true).is_some_and(|r| r.success == Some(true)));
                    let n = if saved { n / 2 } else { n };
                    self.damage_said(format!("{name}: {act_name} > {} ", self.who_name(target)), target, n, *damage_type, Some(me.who));
                }
            }
            ActEffect::Script { function } => {
                self.sync_script_player();
                let t = self.who_tile(target);
                let key = self.who_key(me.who);
                let args = vec![rhai::Dynamic::from(key), rhai::Dynamic::from(t.0 as f64 + 0.5), rhai::Dynamic::from(t.1 as f64 + 0.5)];
                let actions = self.scripts.call_args(&mut self.world, function, args, None);
                self.events.runner.push(&actions, &crate::events::runner::ActionCtx::default());
                self.fight_log(format!("{name}: {act_name}"));
            }
        }
        self.pay_uses(me.who, &a);
        if let Some(c) = &mut self.fight {
            match a.cost {
                ActCost::Action => c.turn.action = true,
                ActCost::Bonus => c.turn.bonus = true,
                ActCost::Reaction => {
                    if let Some(f) = c.fighter_mut(me.who) {
                        f.reacted = true;
                    }
                }
                ActCost::Free => {}
            }
        }
        Ok(())
    }

    // ----------------------------------------------------------- outside fights

    /// Whether a class action's effect works outside a fight (healing, a script); the others
    /// (rage, extra actions, strikes, saves of foes, buffs that last rounds) need one.
    pub(in crate::runtime) fn works_outside(effect: &ActEffect) -> bool {
        matches!(effect, ActEffect::Heal { .. } | ActEffect::HealPool | ActEffect::HealAllies { .. } | ActEffect::Script { .. } | ActEffect::Shape { .. } | ActEffect::Boon { .. })
    }

    /// A dragonborn's breath as a save action (SRD 5.2.1): its ancestry's damage type, a 15 ft
    /// cone or a 30 ft line, the dice of its level, a DEX save against 8 + CON + proficiency. The
    /// breather's own: the hero's race, ancestry and level, a party member's (its definition's race,
    /// the ancestry among its class's choices, its level), never the hero's for a member.
    fn breath_action(&self, who: Who, by_level: &[(u32, String)], line: bool) -> Option<crate::srd::StatAction> {
        use crate::skills::{Area, Shape};
        use crate::srd::DamageType as D;
        let ((race, choices), level) = (self.race_of(who)?, self.who_class_level(who));
        let choice = race.choices.iter().find(|c| c.kind == crate::races::ChoiceKind::Ancestry)?;
        let pick = choices.get(&choice.id)?.first()?;
        let t = choice.grants.get(pick).and_then(|t| D::parse(t))?;
        let dice = crate::skills::dice_at(by_level, level)?.to_string();
        let (area, save) = if line { (Area { shape: Shape::Line, feet: 30, width: 0 }, Ability::Dex) } else { (Area { shape: Shape::Cone, feet: 15, width: 0 }, Ability::Dex) };
        let dc = 8 + self.who_mod(who, Ability::Con) + crate::srd::abilities::proficiency_bonus(level);
        Some(crate::srd::StatAction { name: "Breath Weapon".into(), area: Some(area), save, dc, dice, damage_type: Some(t), half: true, ..Default::default() })
    }

    /// The tiles a Breath Weapon (class action `id` of `who`'s) covers when breathed towards `at`; none for another action.
    pub(in crate::runtime) fn breath_tiles(&self, who: Who, id: &str, at: crate::grid::TilePos) -> Vec<crate::grid::TilePos> {
        let Some(a) = self.class_acts(who).into_iter().find(|a| a.id == id) else { return Vec::new() };
        let ActEffect::Breath { by_level, line } = &a.effect else { return Vec::new() };
        self.breath_action(who, by_level, *line).map_or_else(Vec::new, |b| self.area_tiles(who, &self.action_spell(&b), at))
    }

    /// Spends one use of resource `id` of `who`'s.
    pub(in crate::runtime) fn pay_class_resource(&mut self, who: Who, id: &str) {
        self.spend(who, id, 1);
    }

    /// Spends class action `id`'s use and its cost of the turn (in a fight).
    pub(in crate::runtime) fn pay_class_act(&mut self, who: Who, id: &str) {
        let Some(a) = self.class_acts(who).into_iter().find(|a| a.id == id) else { return };
        self.pay_uses(who, &a);
        if let Some(c) = &mut self.fight {
            match a.cost {
                ActCost::Action => c.turn.action = true,
                ActCost::Bonus => c.turn.bonus = true,
                ActCost::Reaction => {
                    if let Some(f) = c.fighter_mut(who) {
                        f.reacted = true;
                    }
                }
                ActCost::Free => {}
            }
        }
    }

    /// The class actions of `who` (the hero, a party member who acts: [`Game::actor`]) for the action bar outside
    /// fights, with why one can't be used now.
    pub(in crate::runtime) fn class_acts_outside(&self, who: Who) -> Vec<(ClassAct, Option<&'static str>)> {
        self.class_acts(who)
            .into_iter()
            .map(|a| {
                let why = if let ActEffect::Spell { .. } = &a.effect {
                    self.trait_spell_refusal(who, &a)
                } else if !Self::works_outside(&a.effect) {
                    Some("Only in a fight")
                } else if !self.has_uses(who, &a) {
                    Some("No uses left")
                } else {
                    None
                };
                (a, why)
            })
            .collect()
    }

    /// Why the spell class action `a` casts without a slot (a feat's, a species') can't be cast outside a fight now.
    pub(in crate::runtime) fn trait_spell_refusal(&self, who: Who, a: &ClassAct) -> Option<&'static str> {
        let ActEffect::Spell { spell, .. } = &a.effect else { return None };
        let d = self.project.db.spell(spell)?;
        if !self.has_uses(who, a) {
            Some("No uses left")
        } else if a.cost == ActCost::Reaction {
            Some("Only in a fight")
        } else if self.in_own_shape(who) {
            Some("A beast's shape")
        } else if self.who_armor_untrained(who) {
            Some("Untrained armor")
        } else if d.starts_fight() && !self.hostile_in_sight(crate::runtime::combat::ATTACK_SIGHT) {
            Some("No enemy in sight")
        } else {
            None
        }
    }

    /// The class action of `who`'s that casts spell `id` without a spell slot (a feat's, Magic Initiate; a species'), one
    /// with a use left first.
    pub(in crate::runtime) fn trait_spell(&self, who: Who, id: &str) -> Option<ClassAct> {
        let mut acts: Vec<ClassAct> = self.class_acts(who).into_iter().filter(|a| matches!(&a.effect, ActEffect::Spell { spell, .. } if spell == id)).collect();
        let k = acts.iter().position(|a| self.has_uses(who, a)).unwrap_or(0);
        (k < acts.len()).then(|| acts.swap_remove(k))
    }

    /// Whether a use of class action `a`'s resource is left (true for one without a resource).
    pub(in crate::runtime) fn has_uses(&self, who: Who, a: &ClassAct) -> bool {
        a.resource.is_empty() || self.paid_by(who, a).is_some()
    }

    /// What pays for class action `a` now: uses of its own resource, or with too few left one of what it takes `instead`
    /// (Intimidating Presence: of Rage).
    pub(super) fn paid_by<'a>(&self, who: Who, a: &'a ClassAct) -> Option<(&'a str, i32)> {
        let n = a.spend.max(1) as i32;
        [(a.resource.as_str(), n), (a.instead.as_str(), 1)].into_iter().find(|(id, n)| !id.is_empty() && self.uses(who, id).is_some_and(|(left, _)| left >= *n))
    }

    fn pay_uses(&mut self, who: Who, a: &ClassAct) {
        if let Some((id, n)) = self.paid_by(who, a) {
            self.spend(who, id, n);
        }
    }

    /// `who` uses its class action `id` outside a fight (the action bar, a favorite): a use of its resource, no
    /// action. Lay on Hands with companions around asks whom first (the hero among them when a member lays hands).
    pub(in crate::runtime) fn use_class_act_outside(&mut self, who: Who, id: &str) -> Result<(), &'static str> {
        if self.fight.is_some() {
            return Err("In a fight: use the action bar");
        }
        let (a, why) = self.class_acts_outside(who).into_iter().find(|(a, _)| a.id == id).ok_or("No such class action")?;
        // (Wild Shape: leaving the shape needs no use.)
        if matches!(a.effect, ActEffect::Shape { .. }) && self.in_own_shape(who) {
            return self.wild_shape(who, &a);
        }
        if let Some(why) = why {
            return Err(why);
        }
        let level = a.level.max(1) as i32;
        let act_name = crate::lang::tr(&a.name);
        match &a.effect {
            ActEffect::HealPool => {
                if self.start_heal_pick(who, crate::runtime::healing::HealSource::ClassAct(id.to_string())) {
                    return Ok(());
                }
                return self.class_heal_outside(id, who, who);
            }
            ActEffect::Heal { dice, per_level } => {
                let (hp, max) = self.who_hp(who);
                if hp >= max {
                    return Err("Not hurt");
                }
                let n = roll_or_zero(dice) + per_level * level;
                self.combat_heal(who, n);
                self.ui.toast(format!("{act_name} +{n}"));
            }
            ActEffect::HealAllies { feet, per_level } => {
                let mut pool = per_level * level;
                let ts = self.ts();
                let reach = *feet as f32 / 5.0 * ts;
                let at = self.who_pos(who);
                let mut allies = vec![Who::HERO];
                allies.retain(|w| self.who_pos(*w).distance(at) <= reach);
                allies.extend(self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some() && e.body.pos.distance(at) <= reach).map(|e| e.who()));
                allies.sort_by_key(|w| self.who_hp(*w).0);
                let mut healed = 0;
                for w in allies {
                    let (hp, max) = self.who_hp(w);
                    let n = (max / 2 - hp).clamp(0, pool);
                    if n > 0 {
                        self.combat_heal(w, n);
                        pool -= n;
                        healed += n;
                    }
                }
                if healed == 0 {
                    return Err("No one is badly hurt");
                }
                self.ui.toast(format!("{act_name} +{healed}"));
            }
            // (A feat's or a species' spell: cast as from the spellbook, its use spent there; one with modes, or that
            // heals, asks first.)
            ActEffect::Spell { spell, .. } => return self.cast_trait_spell(who, &a, spell),
            // (The beast is chosen in the action bar's list: the use is spent then.)
            ActEffect::Shape { .. } => return self.wild_shape(who, &a),
            ActEffect::Boon { buff, rounds } => {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::apply_buff(l, buff.clone(), (*rounds).max(1) as f32 * conditions::ROUND, &a.id);
                }
                self.ui.toast(act_name.to_string());
            }
            ActEffect::Script { function } => {
                self.sync_script_player();
                let t = self.who_tile(who);
                let key = self.who_key(who);
                let args = vec![rhai::Dynamic::from(key), rhai::Dynamic::from(t.0 as f64 + 0.5), rhai::Dynamic::from(t.1 as f64 + 0.5)];
                let actions = self.scripts.call_args(&mut self.world, function, args, None);
                self.events.runner.push(&actions, &crate::events::runner::ActionCtx::default());
            }
            _ => return Err("Only in a fight"),
        }
        self.pay_uses(who, &a);
        Ok(())
    }

    /// Lay on Hands of `by` outside a fight on `target` (the hero or a companion): as much as it lacks, from the pool; or
    /// the healing spell of a feat or a species.
    pub(in crate::runtime) fn class_heal_outside(&mut self, id: &str, by: Who, target: Who) -> Result<(), &'static str> {
        let a = self.class_acts(by).into_iter().find(|a| a.id == id).ok_or("No such class action")?;
        if let ActEffect::Spell { spell, .. } = &a.effect {
            return self.cast_outside(by, spell, None, false, Some(&a), target);
        }
        let (hp, max) = self.who_hp(target);
        let pool = self.uses(by, &a.resource).map_or(0, |u| u.0);
        let n = (max - hp).clamp(0, pool);
        if n == 0 {
            return Err(if pool == 0 { "No uses left" } else { "Not hurt" });
        }
        self.combat_heal(target, n);
        self.spend(by, &a.resource, n);
        self.ui.toast(format!("{} > {} +{n}", crate::lang::tr(&a.name), self.who_name(target)));
        Ok(())
    }

    /// Who class action `id` goes to without a named target: itself, the nearest foe or the
    /// most hurt ally in range.
    pub(super) fn class_act_default_target(&self, id: &str) -> Option<Who> {
        let c = self.fight.as_ref()?;
        let me = c.current().clone();
        let a = self.class_acts(me.who).into_iter().find(|a| a.id == id)?;
        match self.act_target(&a) {
            ActTarget::Myself | ActTarget::Tile { .. } => Some(me.who),
            ActTarget::Foe { .. } => c.order.iter().filter(|f| f.side != me.side && !f.out).map(|f| f.who).min_by_key(|w| self.tiles_between(me.who, *w)),
            ActTarget::Ally { tiles, myself } => c
                .order
                .iter()
                .filter(|f| f.side == me.side && !f.out && (myself || f.who != me.who))
                .map(|f| f.who)
                .filter(|w| self.tiles_between(me.who, *w) <= tiles)
                .min_by_key(|w| {
                    let (hp, max) = self.who_hp(*w);
                    (hp * 100 / max.max(1), self.tiles_between(me.who, *w))
                }),
        }
    }

    /// Whom a class action is used on ([`ActEffect::target`]); a spell's by the spell (a race's or
    /// a feat's): one that harms (an attack, a save, damage) at a foe in its range, else one of the
    /// caster's own range (Self) on the caster, else an ally in its range or the caster (Cure
    /// Wounds, Longstrider).
    pub(in crate::runtime) fn act_target(&self, a: &ClassAct) -> ActTarget {
        let ActEffect::Spell { spell, .. } = &a.effect else { return a.effect.target() };
        let Some(d) = self.project.db.spell(spell).map(|d| d.in_mode(self.resolving.mode)) else { return a.effect.target() };
        let tiles = if d.range == crate::skills::SpellRange::Caster { d.area.map_or(1, |r| (r.feet / 5).max(1) as i32) } else { d.range.tiles() };
        // (A teleport: the tile it goes to, picked within its range; so with an illusion, a script at a place.)
        if d.aims_at_tile() && d.range != crate::skills::SpellRange::Caster {
            return ActTarget::Tile { tiles: d.range.tiles().max(1) };
        }
        // (A mark of the caster's on a foe, Hunter's Mark, aims at a foe too.)
        if d.offensive() || d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Mark { .. })) {
            ActTarget::Foe { tiles }
        } else if d.range == crate::skills::SpellRange::Caster {
            ActTarget::Myself
        } else {
            ActTarget::Ally { tiles, myself: true }
        }
    }

    fn tiles_between(&self, a: Who, b: Who) -> i32 {
        self.who_dist(a, b)
    }

    /// The attacks the Attack action makes (Extra Attack, Multiattack).
    pub(super) fn multiattack_of(&self, who: Who) -> u32 {
        // (The hero's by his class; a stat block's own, a party member's of a class as its levels made it.)
        if who == Who::HERO && self.world.hero.shape.is_none() {
            if self.one_attack(who) { 1 } else { self.hero_traits().map_or(1, |t| t.attacks.max(1)) }
        } else {
            self.who_block(who).map_or(1, |b| if self.one_attack(who) { 1 } else { b.multiattack.max(1) })
        }
    }

    /// Whether `who`'s Attack action gives one attack only (`Buff::OneAttack`: Slow, "it can make only one attack if it takes the
    /// Attack action"): one with a class, its Extra Attack; a monster's Multiattack is another action (SRD 5.2.1, *Multiattack*).
    pub(super) fn one_attack(&self, who: Who) -> bool {
        conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::OneAttack)) && (who == Who::HERO || self.who_block(who).is_some_and(|b| !b.features.iter().any(|f| f.name.starts_with("Multiattack"))))
    }

    /// An unarmed strike (Martial Arts' die and DEX for a monk; 1 + STR otherwise).
    // A fighter without a class has default traits, whose `crit_from` is 0: that is a critical hit on a 20, not on every hit.
    fn unarmed_spec(&self, who: Who) -> Option<AttackSpec> {
        let t = self.who_traits(who).unwrap_or_default();
        let (str_m, dex_m) = (self.who_mod(who, Ability::Str), self.who_mod(who, Ability::Dex));
        let (m, ability) = if t.martial_arts && dex_m > str_m { (dex_m, Ability::Dex) } else { (str_m, Ability::Str) };
        let die = if t.martial_arts { self.who_number(who, "martial_arts.dice_value").max(4) } else { 0 };
        let base = if die > 0 { format!("1d{die}") } else { "1".into() };
        let dice = if m == 0 { base } else { format!("{base}{m:+}") };
        Some(AttackSpec { name: crate::lang::tr_ui("Unarmed strike").into_owned(), bonus: m + self.who_prof(who), dice, damage_type: Some(DamageType::Bludgeoning), reach: 1, crit_on: if t.crit_from == 0 { 20 } else { t.crit_from.min(20) }, ability: Some(ability), ..Default::default() })
    }

    // -------------------------------------------------------------------- the turn's start

    /// A fighter's turn starts: rage goes on or ends, Reckless Attack and Sacred Weapon count
    /// down, Survivor heals.
    pub(super) fn class_turn_start(&mut self, who: Who) {
        // (Once per turn; the Boon of Combat Prowess's miss turned into a hit: until the start of its own next turn.)
        if let Some(c) = &mut self.fight {
            c.once.retain(|(w, what)| *what == "hit-on-miss" && *w != who);
        }
        let fx = self.fx(who);
        if fx.rage > 0 {
            // (Ten minutes at most; a turn without an attack ends it earlier: `class_turn_end`.)
            if fx.rage <= 1 {
                self.end_rage(who);
            } else if let Some(x) = self.fx_mut(who) {
                x.rage -= 1;
                x.rage_kept = false;
            }
        }
        if let Some(x) = self.fx_mut(who) {
            x.reckless = false;
            if x.weapon_buff.1 > 0 {
                x.weapon_buff.1 -= 1;
            }
        }
        // Survivor: at half its hit points or fewer.
        if let Some((base, a)) = self.who_rider(who, |e| if let FeatureEffect::StartOfTurnHeal { base, ability } = e { Some((*base, *ability)) } else { None }) {
            let (hp, max) = self.who_hp(who);
            if hp > 0 && hp * 2 <= max {
                let n = base + self.who_mod(who, a);
                self.combat_heal(who, n);
                self.fight_log(format!("{}: {} +{n}", self.who_name(who), crate::lang::tr_ui("recovers")));
            }
        }
    }

    /// A fighter's turn is over: a rage lasts until the end of the turn after the one it was begun or kept in (SRD 5.2.1:
    /// by attacking an enemy, making one roll a saving throw, or a Bonus Action; Persistent Rage keeps it anyway).
    pub(super) fn class_turn_end(&mut self, who: Who) {
        // (The AI's: a Bonus Action it has left keeps it.)
        let spare = self.fight.as_ref().is_some_and(|c| c.current().who == who && c.current().ai && !c.turn.bonus) && conditions::can_act(self.who_conditions(who));
        if spare && self.rage_ends_now(who) {
            let name = self.class_acts(who).into_iter().find(|a| a.effect == ActEffect::Rage).map(|a| crate::lang::tr(&a.name).to_string()).unwrap_or_default();
            self.extend_rage(who, &name);
        }
        if self.rage_ends_now(who) {
            self.end_rage(who);
        }
    }

    /// Whether `who` rages and nothing has kept the rage going since its turn began: it ends with the turn.
    fn rage_ends_now(&self, who: Who) -> bool {
        let fx = self.fx(who);
        fx.rage > 0 && !fx.rage_kept && !self.who_traits(who).is_some_and(|t| t.riders.contains(&FeatureEffect::PersistentRage))
    }

    /// Rages that are over at once (SRD 5.2.1): the one raging is incapacitated, or puts on heavy armor; a Persistent Rage only
    /// when it is unconscious, or for the armor.
    pub(in crate::runtime) fn drop_rages(&mut self) {
        let Some(c) = &self.fight else { return };
        for who in c.order.iter().filter(|f| f.fx.rage > 0).map(|f| f.who).collect::<Vec<_>>() {
            let list = self.who_conditions(who);
            let out = if self.who_traits(who).is_some_and(|t| t.riders.contains(&FeatureEffect::PersistentRage)) { conditions::has(list, Condition::Unconscious) } else { !conditions::can_act(list) };
            if out || self.in_heavy_armor(who) {
                self.end_rage(who);
            }
        }
    }

    fn in_heavy_armor(&self, who: Who) -> bool {
        self.worn(who, crate::defs::EquipSlot::Body).and_then(|id| self.project.db.item(id)?.armor.as_ref()?.category) == Some(crate::defs::ArmorCategory::Heavy)
    }

    /// `who` has begun to rage (SRD 5.2.1): its concentration ends, a spell held ready with it, and with Mindless Rage what
    /// it is immune to now.
    fn begins_to_rage(&mut self, who: Who) {
        let name = self.who_name(who);
        if let Some(source) = self.concentration_of(who) {
            self.end_concentration(who);
            self.fight_log(format!("{name}: {} {}", self.source_name(&source), crate::lang::tr_ui("ends")));
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.readied_spell = None;
        }
        for id in self.who_traits(who).map_or(Vec::new(), |t| t.rage_immunities) {
            let Some(c) = Condition::parse(&id).filter(|c| conditions::has(self.who_conditions(who), *c)) else { continue };
            if let Some(l) = self.who_conditions_mut(who) {
                conditions::remove(l, c);
            }
            self.fight_log(format!("{name}: {} {}", crate::lang::tr_ui(c.name()), crate::lang::tr_ui("ends")));
        }
    }

    /// Initiative is rolled: who has Persistent Rage gets its uses of Rage back (SRD 5.2.1: all of them, once until it
    /// finishes a long rest). It may choose to; the game does it when half of them or more are spent.
    pub(super) fn regain_rages(&mut self) {
        let whos: Vec<Who> = self.fight.as_ref().map_or(Vec::new(), |c| c.order.iter().map(|f| f.who).collect());
        for who in whos {
            let Some(t) = self.who_traits(who).filter(|t| t.riders.contains(&FeatureEffect::PersistentRage)) else { continue };
            let Some(rage) = t.acts.iter().find(|a| a.effect == ActEffect::Rage) else { continue };
            let (left, max) = self.uses(who, &rage.resource).unwrap_or_default();
            if (max - left) * 2 < max || max == 0 || self.spent_of(who).contains_key(RAGES_REGAINED) {
                continue;
            }
            if let Some(spent) = self.spent_mut(who) {
                spent.remove(&rage.resource);
                spent.insert(RAGES_REGAINED.into(), 1);
            }
            self.fight_log(format!("{}: {} {max}/{max}", self.who_name(who), crate::lang::tr(&rage.name)));
        }
    }

    /// `who` takes a Bonus Action to extend its rage (called `rage`), until the end of its next turn.
    fn extend_rage(&mut self, who: Who, rage: &str) {
        if let Some(x) = self.fx_mut(who) {
            x.rage_kept = true;
        }
        if let Some(c) = &mut self.fight {
            c.turn.bonus = true;
        }
        self.fight_log(format!("{}: {rage} {}", self.who_name(who), crate::lang::tr_ui("holds")));
    }

    /// A rage ends (time, a turn without fighting, the fight's end): a frenzy leaves exhaustion.
    pub(super) fn end_rage(&mut self, who: Who) {
        let fx = self.fx(who);
        if fx.rage == 0 {
            return;
        }
        if let Some(x) = self.fx_mut(who) {
            (x.rage, x.rage_kept, x.frenzied) = (0, false, false);
        }
        if fx.frenzied {
            if let Some(l) = self.who_conditions_mut(who) {
                conditions::apply(l, &ConditionSpec::new(Condition::Exhaustion, 0.0));
            }
            // (Exhaustion 6 is death, SRD 5.2.1: a party member's here, the hero's by the frame's check.)
            if let (Some(uid), true) = (who.npc(), conditions::rules(self.who_conditions(who)).dead) {
                if let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid) {
                    self.set_hp_at(i, 0);
                    self.defeat(i);
                }
            }
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("rage ends")));
    }

    // --------------------------------------------------------------------------- attacks

    /// An attack with what the attacker's features add: Sacred Weapon's bonus, rage's damage on
    /// STR melee attacks.
    pub(super) fn buffed(&self, who: Who, spec: &AttackSpec) -> AttackSpec {
        let mut s = spec.clone();
        // (Exhaustion: every attack roll 2 less a level, SRD 5.2.1; spell attacks too.)
        s.bonus -= crate::srd::conditions::d20_penalty(self.who_conditions(who));
        let fx = self.fx(who);
        if spec.spell {
            return s;
        }
        if fx.weapon_buff.1 > 0 {
            s.bonus += fx.weapon_buff.0;
        }
        if fx.rage > 0 && !s.ranged && s.ability.is_none_or(|a| a == Ability::Str) {
            let n = if self.who_classes(who).is_empty() { 2 } else { self.who_number(who, "rage_damage_bonus") as i32 };
            if n != 0 {
                s.dice = format!("{}{n:+}", s.dice);
            }
        }
        s
    }

    /// Whether the attacker or the target is reckless for this attack (advantage).
    pub(super) fn reckless_edge(&self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        let mine = self.fx(who).reckless && !spec.ranged && !spec.spell && spec.ability.is_none_or(|a| a == Ability::Str);
        mine || self.fx(target).reckless
    }

    /// A Bardic Inspiration die turns a missed attack into a hit when it can.
    pub(super) fn inspire_attack(&mut self, who: Who, roll: &mut crate::srd::combat::AttackRoll) {
        let die = self.fx(who).inspiration;
        if die == 0 || roll.hit || roll.d20 == 1 || roll.total + (die as i32) < roll.ac {
            return;
        }
        let d = crate::srd::dice::die(die) as i32;
        if let Some(x) = self.fx_mut(who) {
            x.inspiration = 0;
        }
        roll.total += d;
        roll.hit = roll.total >= roll.ac;
        self.fight_log(format!("{}: {} +{d}", self.who_name(who), crate::lang::tr_ui("inspiration")));
    }

    /// The damage a hit's riders add: Sneak Attack, Colossus Slayer, Divine Strike (critical:
    /// their dice twice).
    pub(super) fn rider_damage(&mut self, who: Who, target: Who, spec: &AttackSpec, mode: Mode, crit: bool) -> i32 {
        if spec.spell {
            return 0;
        }
        let Some(t) = self.who_traits(who) else { return 0 };
        let mut extra = 0;
        let mul = if crit { 2 } else { 1 };
        // Sneak Attack: a finesse or ranged weapon, advantage or an ally next to the target.
        if t.riders.contains(&FeatureEffect::SneakAttack) && (spec.ranged || spec.finesse) && mode != Mode::Disadvantage {
            let side = self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| f.side);
            let ally_near = self.fight.as_ref().is_some_and(|c| {
                c.order.iter().any(|f| Some(f.side) == side && f.who != who && !f.out && !f.down && conditions::can_act(self.who_conditions(f.who)) && self.who_dist(f.who, target) <= 1)
            });
            if (mode == Mode::Advantage || ally_near) && self.once(who, "sneak") {
                let n = self.who_number(who, "sneak_attack.dice_count").max(1) * mul;
                let d = roll_or_zero(&format!("{n}d6"));
                extra += d;
                self.fight_log(format!("{}: {} +{d}", self.who_name(who), crate::lang::tr_ui("sneak attack")));
            }
        }
        for (k, r) in t.riders.iter().enumerate() {
            if let FeatureEffect::ExtraDamage { dice, hurt_target, reckless, .. } = r {
                // (By the level of the class it comes from: Divine Strike's cleric levels.)
                let at = t.rider_levels.get(k).copied().unwrap_or(t.level);
                let Some((_, d)) = dice.iter().filter(|(l, _)| *l <= at).max_by_key(|(l, _)| *l) else { continue };
                let (hp, max) = self.who_hp(target);
                if *hurt_target && hp >= max {
                    continue;
                }
                // (Frenzy: a Strength attack while raging and attacking recklessly.)
                let fx = self.fx(who);
                if *reckless && !(fx.rage > 0 && fx.reckless && !spec.ranged && !spec.spell && spec.ability.is_none_or(|a| a == Ability::Str)) {
                    continue;
                }
                if !self.once(who, if *reckless { "frenzy" } else if *hurt_target { "hurt" } else { "strike" }) {
                    continue;
                }
                let d = if crit { crate::srd::combat::crit_dice(d) } else { d.clone() };
                extra += roll_or_zero(&d);
            }
        }
        extra
    }

    /// The damage parts a melee weapon hit gets from `who`'s features (Improved Divine Smite).
    pub(super) fn melee_riders(&self, who: Who, spec: &AttackSpec, crit: bool) -> Vec<(i32, Option<DamageType>)> {
        if spec.spell || spec.ranged {
            return Vec::new();
        }
        let Some(t) = self.who_traits(who) else { return Vec::new() };
        t.riders
            .iter()
            .filter_map(|r| if let FeatureEffect::MeleeDamage { dice, damage_type } = r { Some((dice.clone(), *damage_type)) } else { None })
            .map(|(d, ty)| (roll_or_zero(&if crit { crate::srd::combat::crit_dice(&d) } else { d }), ty.or(spec.damage_type)))
            .collect()
    }

    /// Divine Smite at `slot` on `target`: its radiant dice (2d8, 1d8 a level above 1st, at most
    /// 5d8; 1d8 more against the feature's creature types; doubled on a critical hit), the slot
    /// spent.
    pub(super) fn smite_part(&mut self, who: Who, target: Who, slot: u32, crit: bool) -> (i32, Option<DamageType>) {
        let Some((ty, against)) = self.who_rider(who, |e| if let FeatureEffect::Smite { damage_type, extra_against } = e { Some((*damage_type, extra_against.clone())) } else { None }) else { return (0, None) };
        self.spend_slot(who, slot);
        let kind = self.who_block(target).map(|b| b.creature_type.to_ascii_lowercase()).unwrap_or_default();
        let more = !kind.is_empty() && against.iter().any(|a| kind.contains(&a.to_ascii_lowercase()));
        let n = (1 + slot).min(5) + u32::from(more);
        let n = if crit { n * 2 } else { n };
        let d = roll_or_zero(&format!("{n}d8"));
        self.fight_log(format!("{}: {} ({} {slot}) +{d}", self.who_name(who), crate::lang::tr_ui("Divine Smite"), crate::lang::tr_ui("slot")));
        (d, ty)
    }

    /// Song of Rest: the best die of the party's bards (the hero's or a companion's), 0 = none.
    pub(in crate::runtime) fn song_of_rest_die(&self) -> u32 {
        let mut who = vec![Who::HERO];
        who.extend(self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some()).map(|e| e.who()));
        who.into_iter().filter_map(|w| self.who_rider(w, |e| if let FeatureEffect::SongOfRest { die } = e { Some(*die) } else { None })).max().unwrap_or(0)
    }

    /// The target's reaction to a hit's damage, `react` (chosen in `reactions.rs`): Deflect
    /// Missiles against a ranged weapon ([`Self::dodge_hit`] is Uncanny Dodge). Returns the damage left.
    pub(super) fn react_to_hit(&mut self, target: Who, spec: &AttackSpec, amount: i32, react: super::reactions::ReactChoice) -> i32 {
        use super::reactions::ReactChoice;
        let free = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| self.may_react(f) && !f.down && !f.out) && conditions::can_act(self.who_conditions(target));
        if free && !spec.spell && spec.ranged && amount > 0 && react == ReactChoice::Deflect {
            let tname = self.who_name(target);
            if let Some(((dice, a, per), level)) = self.who_traits(target).and_then(|t| t.rider_at(|e| if let FeatureEffect::ReactionReduceRanged { dice, ability, per_level } = e { Some((dice.clone(), *ability, *per_level)) } else { None })) {
                let level = level as i32;
                let cut = roll_or_zero(&dice) + self.who_mod(target, a) + per * level;
                self.set_reacted(target);
                self.fight_log(format!("{tname}: {} (-{cut})", crate::lang::tr_ui("deflects the missile")));
                return (amount - cut).max(0);
            }
        }
        amount
    }

    /// Uncanny Dodge, the target's reaction `react` to a hit it sees coming: half of the whole attack's damage, rounded down
    /// (SRD 5.2.1: "halve the attack's damage against you"), every part of it (a flame tongue's fire, Sneak Attack, a smite).
    pub(super) fn dodge_hit(&mut self, attacker: Who, target: Who, parts: &mut [(i32, Option<DamageType>)], react: super::reactions::ReactChoice) {
        let free = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| self.may_react(f) && !f.down && !f.out) && conditions::can_act(self.who_conditions(target));
        let seen = !self.fight.as_ref().and_then(|c| c.fighter(attacker)).is_some_and(|f| f.hidden) && !conditions::rules(self.who_conditions(attacker)).invisible;
        if react != super::reactions::ReactChoice::UncannyDodge || !free || !seen || parts.iter().all(|p| p.0 <= 0) || self.who_rider(target, |e| (*e == FeatureEffect::ReactionHalveDamage).then_some(())).is_none() {
            return;
        }
        self.set_reacted(target);
        self.fight_log(format!("{}: {}", self.who_name(target), crate::lang::tr_ui("uncanny dodge")));
        halve_whole(parts);
    }

    /// Superior Hunter's Defense (SRD 5.2.1: "When you take damage, you can take a Reaction to give yourself Resistance to that
    /// damage and any other damage of the same type until the end of the current turn"): against the type of `parts` it takes
    /// the most of and has no resistance to yet.
    pub(super) fn hunters_defense(&mut self, target: Who, parts: &[(i32, Option<DamageType>)]) {
        let free = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| self.may_react(f) && !f.down && !f.out) && conditions::can_act(self.who_conditions(target));
        if !free || self.who_rider(target, |e| (*e == FeatureEffect::ReactionResistDamage).then_some(())).is_none() {
            return;
        }
        let defenses = self.fight_defenses(target);
        // (Half of what it would take; resistance, immunity or nothing to halve: no reaction spent on it.)
        let open = |n: i32, t: DamageType| n > 1 && defenses.apply_hit(100, Some(t), crate::srd::HitKind::Magical) >= 100 && self.rage_halves(target, 100, Some(t)) == 100;
        let mut sums: Vec<(i32, DamageType)> = Vec::new();
        for (n, t) in parts.iter().filter_map(|p| Some((p.0, p.1?))) {
            match sums.iter_mut().find(|x| x.1 == t) {
                Some(x) => x.0 += n,
                None => sums.push((n, t)),
            }
        }
        let Some((_, t)) = sums.into_iter().filter(|x| open(x.0, x.1)).rev().max_by_key(|x| x.0) else { return };
        let Some(turn) = self.fight.as_ref().map(|c| c.current().who) else { return };
        let (tag, whose) = (self.who_tag(target), self.who_tag(turn));
        self.set_reacted(target);
        if let Some(l) = self.who_conditions_mut(target) {
            // (Less than a round, counted on the one whose turn it is: over when that turn is.)
            conditions::apply_counted(l, &ConditionSpec::boon(conditions::Buff::Resistance { types: vec![t.id().to_string()] }, conditions::ROUND / 2.0), &format!("act:Superior Hunter's Defense@{tag}"), &whose);
        }
        self.fight_log(format!("{}: {}, {} {}", self.who_name(target), crate::lang::tr_ui("Superior Hunter's Defense"), crate::lang::tr_ui("Resistance"), crate::lang::tr_ui(t.name())));
    }

    fn set_reacted(&mut self, who: Who) {
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.reacted = true;
        }
    }

    /// After a hit: the saves its features call for (Stunning Strike, Open Hand Technique).
    pub(super) fn on_hit_saves(&mut self, who: Who, target: Who, spec: &AttackSpec) {
        if spec.spell || self.fight.as_ref().and_then(|c| c.fighter(target)).is_none_or(|f| f.out || f.down) {
            return;
        }
        let Some(t) = self.who_traits(who) else { return };
        for r in &t.riders {
            let FeatureEffect::OnHitSave { resource, save, ability, condition, rounds, until, melee, flurry, saved } = r else { continue };
            if (*melee && spec.ranged) || (*flurry && !spec.flurry) || conditions::has(self.who_conditions(target), *condition) {
                continue;
            }
            if !resource.is_empty() {
                if self.uses(who, resource).is_none_or(|u| u.0 < 1) || !self.once(who, "stun") {
                    continue;
                }
                self.spend(who, resource, 1);
            }
            let dc = self.feature_dc(who, *ability);
            self.forces_save(who, target);
            let ok = self.who_check(target, save.id(), dc, true).is_some_and(|r| r.success == Some(true));
            let turns_of = self.who_tag(if until.on_target() { target } else { who });
            if ok {
                // (Stunning Strike: slowed, and open to the next attack.)
                for b in saved {
                    if let Some(l) = self.who_conditions_mut(target) {
                        conditions::apply_counted(l, &ConditionSpec::boon(b.clone(), until.secs(1)), "", &turns_of);
                    }
                }
                if !saved.is_empty() {
                    let what: Vec<String> = saved.iter().map(Game::buff_summary).collect();
                    self.fight_log(format!("{}: {}, {}", self.who_name(target), crate::lang::tr_ui("saved"), what.join(", ")));
                }
            } else {
                if let Some(l) = self.who_conditions_mut(target) {
                    conditions::apply_counted(l, &ConditionSpec::new(*condition, if *rounds == 0 { 0.0 } else { until.secs(*rounds) }), "", &turns_of);
                }
                self.fight_log(format!("{}: {}", self.who_name(target), crate::lang::tr_ui(condition.name())));
            }
        }
    }

    /// After a monster's hit: what its attack does besides damage (a wolf's bite: a STR save or
    /// prone; a giant spider's: a CON save against poison damage, half on a success; a grapple
    /// with its escape DC).
    /// `dropped`: the hit's damage dropped the target to 0 hit points; `advantage`: the attack roll had it.
    pub(super) fn hit_riders(&mut self, who: Who, target: Who, spec: &AttackSpec, taken: &[(i32, Option<DamageType>)], dropped: bool, advantage: bool) {
        for r in spec.riders.iter().filter(|r| r.when_dropped == dropped && (advantage || !r.with_advantage)) {
            if self.fight.as_ref().and_then(|c| c.fighter(target)).is_none_or(|f| f.out || (f.down && !dropped)) {
                return;
            }
            if r.max_size.is_some_and(|z| self.who_size(target) > z) || r.moved_ft > spec.run_ft {
                continue;
            }
            // (A phase spider's bite: the one it drops becomes stable, and lies there poisoned.)
            if dropped && self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| !f.saves.stable) {
                self.stabilize(target, "");
            }
            let tname = self.who_name(target);
            let mut missed_by = 0;
            let mut more = super::Taken::new();
            let joined = Self::rider_joins(r);
            let (saved, save_text) = match r.save {
                Some(a) => {
                    self.forces_save(who, target);
                    // (A poisonous bite or sting: advantages against poison count.)
                    self.resolving.poison_save = r.damage_type == Some(DamageType::Poison) || r.condition == Some(conditions::Condition::Poisoned);
                    let rec = self.who_check(target, a.id(), r.dc, true);
                    self.resolving.poison_save = false;
                    let ok = rec.as_ref().is_some_and(|x| x.success == Some(true));
                    missed_by = rec.as_ref().map_or(0, |x| r.dc as i64 - x.total);
                    (ok, Self::save_said(a, rec.as_ref(), r.dc))
                }
                None => (false, String::new()),
            };
            // A diseased bite: a failed save (or the hit, without one) infects the hero or a party member (0.44).
            if !r.disease.is_empty() && !saved {
                if let Some(def) = self.project.db.disease(&r.disease).cloned() {
                    self.catch_disease(target, &def);
                }
                if r.save.is_some() && r.dice.is_empty() && r.condition.is_none() {
                    self.fight_log(format!("{tname}: {save_text}"));
                }
            }
            if !r.dice.is_empty() && !joined {
                let full = super::roll_damage(&r.dice, false);
                let n = if !saved { full } else if r.half { full / 2 } else { 0 };
                let line = format!("{tname}: {save_text}{}", if save_text.is_empty() { "" } else { ", " });
                more = self.damage_said_of(line, target, &[(n, r.damage_type)], Some(who), spec.hit);
            }
            // (Life Drain with a save, or with damage of its own; a hit's alone: `hit_takes_max_hp`.)
            if Self::max_hp_later(r) {
                let all: super::Taken = taken.iter().copied().chain(more).collect();
                self.lose_max_hp(target, &r.max_hp, &all, saved, &spec.name);
            }
            // (Another attack at once: an allosaurus's Bite after its charge.)
            let follows = if r.then_attack.is_empty() || saved { None } else { self.attack_specs(who).into_iter().find(|s| s.name.eq_ignore_ascii_case(&r.then_attack) && !s.ranged) };
            if r.condition.is_none() && r.after.buff.is_none() && r.after.buffs.is_empty() {
                if let Some(s) = follows {
                    self.make_attack(who, target, &s);
                }
                continue;
            }
            let alive = self.fight.as_ref().and_then(|f| f.fighter(target)).is_some_and(|f| !f.out && (!f.down || dropped));
            // (What more it does is known by the attack's name, `action:Bite@130`; a plain condition by nothing.)
            let source = if r.after.is_none() && !r.when_dropped { String::new() } else { format!("{}{}", conditions::ACTION, spec.name) };
            let laid = !saved && alive && self.lay_effect(who, target, &Laid { condition: r.condition, rounds: r.rounds, until: r.until, escape_dc: r.escape_dc, after: &r.after, save: r.save, dc: r.dc, source: &source, missed_by });
            if !laid {
                if saved && r.dice.is_empty() {
                    self.fight_log(format!("{tname}: {save_text}"));
                }
                continue;
            }
            let saved_text = if save_text.is_empty() || !r.dice.is_empty() { String::new() } else { format!("{save_text}, ") };
            let what = r.condition.map(|c| crate::lang::tr_ui(c.name()).into_owned()).or_else(|| r.after.buff.iter().chain(&r.after.buffs).next().map(Self::buff_summary)).unwrap_or_default();
            self.fight_log(format!("{tname}: {saved_text}{what}"));
            if let Some(s) = follows {
                self.make_attack(who, target, &s);
            }
        }
    }

    /// Whether the damage of a hit's effect `r` is the hit's own ("Hit: 5 (1d6 + 2) Piercing damage plus 2 (1d4) Poison damage"): no
    /// save stands before it, so it is one hit with the rest, doubled and halved with it.
    pub(super) fn rider_joins(r: &crate::srd::HitRider) -> bool {
        !r.dice.is_empty() && r.save.is_none() && !r.when_dropped && r.max_hp.is_none()
    }

    /// A saving throw as the fight's log says it: "WIS 9/15 failed".
    pub(super) fn save_said(a: Ability, rec: Option<&crate::srd::RollRecord>, dc: i32) -> String {
        let ok = rec.is_some_and(|x| x.success == Some(true));
        format!("{} {}/{dc} {}", a.shown(), rec.map_or(0, |x| x.total), crate::lang::tr_ui(if ok { "saved" } else { "failed" }))
    }

    /// Lays on `target` what a failed save against `who`'s action, hit or feature does: the condition and what comes with it
    /// ([`crate::srd::Aftermath`]). False when it is immune to the condition.
    pub(super) fn lay_effect(&mut self, who: Who, target: Who, e: &Laid) -> bool {
        if e.condition.is_some_and(|c| self.immune_to_condition(target, c)) {
            return false;
        }
        let a = e.after;
        let tag = self.who_tag(who);
        let turns_of = if e.until.on_target() { self.who_tag(target) } else { tag.clone() };
        let badly = !a.worse.is_empty() && e.missed_by >= 5;
        let rounds = if badly && a.worse_rounds > 0 { a.worse_rounds } else { e.rounds };
        let secs = if rounds == 0 { 0.0 } else { e.until.secs(rounds) };
        let source = if e.source.is_empty() { String::new() } else { format!("{}@{tag}", e.source) };
        let mut list: Vec<Condition> = e.condition.into_iter().collect();
        for c in a.also.iter().chain(a.worse.iter().filter(|_| badly)) {
            if !list.contains(c) && !self.immune_to_condition(target, *c) {
                list.push(*c);
            }
        }
        let repeat = e.save.filter(|_| a.repeat || a.repeat_hurt).map(|s| conditions::RepeatSave { ability: s.id().into(), dc: e.dc, then: a.then, then_repeats: a.then_repeats, then_secs: secs, hurt: a.repeat_hurt, no_turns: !a.repeat, ..Default::default() });
        // (An otyugh's bite, a death dog's: a save after each long rest.)
        let repeat = if a.rest_dc > 0 { Some(conditions::RepeatSave { ability: "con".into(), dc: a.rest_dc as i32, no_turns: true, rest: true, max_hp_dice: a.rest_max_hp.clone(), ..Default::default() }) } else { repeat };
        let mut buff = a.buff.clone();
        if let Some(conditions::Buff::Compelled { mark, .. }) = &mut buff {
            *mark = tag.clone();
        }
        // (All its tentacles or claws are full: no further creature is held.)
        if list.contains(&Condition::Grappled) && self.holds_at_once(who) > 1 {
            let held = self.held_by(who);
            if !held.contains(&target) && held.len() >= self.holds_at_once(who) {
                return false;
            }
        }
        let Some(l) = self.who_conditions_mut(target) else { return false };
        for (k, c) in list.iter().enumerate() {
            let spec = ConditionSpec { ongoing: a.ongoing.clone().filter(|_| k == 0), ..ConditionSpec::new(*c, secs) };
            conditions::apply_counted(l, &spec, &source, &turns_of);
            conditions::set_origin(l, *c, &tag, if k == 0 { e.escape_dc } else { 0 });
        }
        for b in buff.into_iter().chain(a.buffs.iter().cloned()) {
            conditions::apply_counted(l, &ConditionSpec::boon(b, secs), &source, &turns_of);
        }
        l.iter_mut().filter(|x| x.source == conditions::BURNING && x.by.is_empty()).for_each(|x| x.by = tag.clone());
        if !source.is_empty() {
            for x in l.iter_mut().filter(|x| x.source == source) {
                x.repeat = repeat.clone();
                x.hurt_ends = a.hurt_ends || x.condition == Some(Condition::Unconscious);
                x.lasts_while = a.lasts_while;
                x.shares = a.shares_damage;
                // (Where only the worse failure puts to sleep, a pseudodragon's sting: only the sleeper can be woken.)
                x.shaken = a.shaken && (x.condition == Some(Condition::Unconscious) || !a.worse.contains(&Condition::Unconscious));
                x.on_source_turn = a.on_own_turn && x.ongoing.is_some();
            }
        }
        // (A grapple: the grappler holds it; it ends when they part.)
        if list.contains(&Condition::Grappled) {
            if let Some(f) = self.fight.as_mut().and_then(|f| f.fighter_mut(who)) {
                f.grappling = Some(target);
            }
        }
        true
    }

    /// What `source` (`act:Turn Undead@player`, `bless@130`) is called, translated.
    pub(in crate::runtime) fn source_name(&self, source: &str) -> String {
        let id = source.rsplit_once('@').map_or(source, |(id, _)| id);
        match id.strip_prefix("act:").or_else(|| id.strip_prefix(conditions::ACTION)) {
            Some(name) => crate::lang::tr(name).to_string(),
            None => self.project.db.spell(id).map(|d| crate::lang::tr(&d.name).to_string()).unwrap_or_default(),
        }
    }

    /// `who` took damage: what damage ends is over (Turn Undead, a sleeping breath), and the saves it makes when hurt are made.
    pub(in crate::runtime) fn hurt_ends(&mut self, who: Who) {
        self.witnessed(who);
        let list = self.who_conditions(who);
        // (Charm Person: only when its caster or that one's side does it; and not by a vampire's Bite.)
        let by = self.resolving.killer;
        let spares = self.resolving.action.as_ref().is_some_and(|a| a.spares_charm);
        let ends = |a: &conditions::ActiveCondition| {
            let giver = conditions::caster_tag(&a.source).and_then(|t| self.who_of_tag(t));
            a.hurt_ends && !(spares && giver == by && a.condition == Some(Condition::Charmed)) && (!a.hurt_by_giver || giver.zip(by).is_some_and(|(g, b)| self.willing(g, b)))
        };
        let over_now: Vec<bool> = list.iter().map(ends).collect();
        if !over_now.contains(&true) && !list.iter().any(|a| a.repeat.as_ref().is_some_and(|r| r.hurt)) {
            return;
        }
        // (A poison's sleep alone: it wakes, still poisoned.)
        let mut over: Vec<String> = list.iter().zip(&over_now).filter(|(a, now)| **now && a.condition != Some(Condition::Unconscious)).map(|(a, _)| a.source.clone()).collect();
        over.sort();
        over.dedup();
        let wakes = list.iter().any(|a| a.hurt_ends && a.condition == Some(Condition::Unconscious));
        if let Some(l) = self.who_conditions_mut(who) {
            l.retain(|a| !(a.hurt_ends && (a.condition == Some(Condition::Unconscious) || over.contains(&a.source))) && !over.contains(&a.source));
        }
        if self.fight.is_some() {
            let name = self.who_name(who);
            for s in &over {
                self.fight_log(format!("{name}: {} {}", self.source_name(s), crate::lang::tr_ui("ends")));
            }
            if wakes {
                self.fight_log(format!("{name} {}", crate::lang::tr_ui("wakes up")));
            }
        }
        self.repeat_when_hurt(who);
    }

    /// What lasts only while the one who did it stands (or can act: a cleric's Turn Undead) is over when that one doesn't.
    pub(super) fn drop_unheld(&mut self) {
        let Some(c) = &self.fight else { return };
        for who in c.order.iter().filter(|f| !f.out).map(|f| f.who).collect::<Vec<_>>() {
            let mut over: Vec<String> = Vec::new();
            for a in self.who_conditions(who).iter().filter(|a| !a.lasts_while.is_default()) {
                let by = self.caster_in_fight(&a.source);
                let gone = by.and_then(|b| self.fight.as_ref().and_then(|c| c.fighter(b))).is_some_and(|f| f.out || f.down);
                let idle = a.lasts_while == conditions::LastsWhile::Able && by.is_some_and(|b| !conditions::can_act(self.who_conditions(b)));
                if (gone || idle) && !over.contains(&a.source) {
                    over.push(a.source.clone());
                }
            }
            for s in over {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::remove_source(l, &s);
                }
                self.fight_log(format!("{}: {} {}", self.who_name(who), self.source_name(&s), crate::lang::tr_ui("ends")));
            }
        }
    }

    /// `who` ended its turn: what lasts only while the one who did it is in its line of sight (`LastsWhile::Seen`: a nalfeshnee's
    /// Horror Nimbus) is over when that one isn't.
    pub(super) fn drop_unseen(&mut self, who: Who) {
        let mut over: Vec<String> = Vec::new();
        for a in self.who_conditions(who).iter().filter(|a| a.lasts_while == conditions::LastsWhile::Seen) {
            let out = self.caster_in_fight(&a.source).is_some_and(|b| self.cover(who, b) == crate::srd::combat::Cover::Total);
            if out && !over.contains(&a.source) {
                over.push(a.source.clone());
            }
        }
        for s in over {
            if let Some(l) = self.who_conditions_mut(who) {
                conditions::remove_source(l, &s);
            }
            self.fight_log(format!("{}: {} {}", self.who_name(who), self.source_name(&s), crate::lang::tr_ui("ends")));
        }
    }

    /// One who can do only one thing on its turn (`Buff::OneThing`: Abjure Foes) has begun to move, to act or taken a Bonus
    /// Action: the other two are gone for this turn. Asked whenever the turn goes on.
    pub(super) fn one_thing(&mut self) {
        let Some(who) = self.fight.as_ref().map(|c| c.current().who) else { return };
        let either = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::OneAction));
        if !conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::OneThing)) {
            // (An action or a Bonus Action, not both: a copper dragon's Slowing Breath. It moves as it likes.)
            if let Some(t) = self.fight.as_mut().map(|c| &mut c.turn).filter(|_| either) {
                if t.action || t.attacked {
                    t.bonus = true;
                } else if t.bonus {
                    (t.action, t.attacks_left) = (true, 0);
                }
            }
            return;
        }
        let Some(t) = self.fight.as_mut().map(|c| &mut c.turn) else { return };
        let (moved, acted) = (t.moved > t.stood, t.action || t.attacked);
        if !moved && !acted && !t.bonus {
            return;
        }
        if moved {
            (t.action, t.bonus, t.attacks_left) = (true, true, 0);
        } else {
            // (An Attack action's other attacks are part of it.)
            if !acted {
                (t.action, t.attacks_left) = (true, 0);
            }
            (t.bonus, t.rooted, t.speed) = (true, true, t.moved);
        }
    }

    /// Whether `f` may take a reaction: it has taken none since its last turn, and nothing keeps it from it (`Buff::NoReactions`).
    pub(super) fn may_react(&self, f: &super::Fighter) -> bool {
        !f.reacted && !conditions::buffs(self.who_conditions(f.who)).any(|b| matches!(b, conditions::Buff::NoReactions | conditions::Buff::Confused))
    }

    /// Whom `who` holds in its grapples now (a roper's tentacles).
    pub(super) fn held_by(&self, who: Who) -> Vec<Who> {
        let tag = self.who_tag(who);
        let Some(c) = &self.fight else { return Vec::new() };
        c.order.iter().filter(|f| !f.out && f.who != who).map(|f| f.who).filter(|w| conditions::origin_of(self.who_conditions(*w), Condition::Grappled) == tag).collect()
    }

    /// How many creatures `who` can hold at once with the attacks that grapple (`HitRider::holds`: a roper's six tentacles).
    pub(super) fn holds_at_once(&self, who: Who) -> usize {
        self.who_block(who).and_then(|b| b.attacks.iter().flat_map(|a| &a.on_hit).filter(|r| r.condition == Some(Condition::Grappled)).map(|r| r.holds).max()).unwrap_or(0).max(1) as usize
    }

    /// How far (tiles) a creature may stand from `who` and still be grappled by it: next to it, or the reach of its grappling
    /// attack or action (a giant constrictor's 10 ft).
    pub(super) fn grapple_reach(&self, who: Who) -> i32 {
        let Some(b) = self.who_block(who) else { return 1 };
        let hits = b.attacks.iter().filter(|a| a.on_hit.iter().any(|r| r.condition == Some(Condition::Grappled))).map(|a| a.reach_ft);
        let acts = b.actions.iter().filter(|a| a.condition == Some(Condition::Grappled)).map(|a| a.range_ft);
        hits.chain(acts).max().map_or(1, |ft| (ft / 5) as i32).max(1)
    }

    // ---------------------------------------------------------------------------- damage

    /// Damage about to land on `target`: rage's resistance and temporary hit points take their
    /// part. Returns what is left.
    pub(super) fn class_absorb(&mut self, target: Who, amount: i32, t: Option<DamageType>) -> i32 {
        let fx = self.fx(target);
        let mut n = amount;
        if fx.rage > 0 && matches!(t, Some(DamageType::Bludgeoning | DamageType::Piercing | DamageType::Slashing)) {
            n /= 2;
        }
        self.soak_temp_hp(target, n)
    }

    /// Rage's resistance on one part of the damage: half of bludgeoning, piercing and slashing.
    pub(super) fn rage_halves(&self, target: Who, n: i32, t: Option<DamageType>) -> i32 {
        if self.fx(target).rage > 0 && matches!(t, Some(DamageType::Bludgeoning | DamageType::Piercing | DamageType::Slashing)) {
            n / 2
        } else {
            n
        }
    }

    /// Hit points about to drop to 0: Relentless Rage's CON save keeps 1. True = it stays up.
    pub(in crate::runtime) fn relentless(&mut self, who: Who) -> bool {
        // (Relentless Endurance: 1 hit point instead, once per its rest.)
        if let Some(res) = self.who_rider(who, |e| if let FeatureEffect::Endurance { resource } = e { Some(resource.clone()) } else { None }) {
            if self.uses(who, &res).is_some_and(|(left, _)| left > 0) {
                self.spend(who, &res, 1);
                self.fight_log(format!("{}: {}", self.who_name(who), crate::lang::tr_ui("relentless endurance")));
                return true;
            }
        }
        if self.fx(who).rage == 0 {
            return false;
        }
        let Some(dc) = self.who_rider(who, |e| if let FeatureEffect::DropTo1 { dc } = e { Some(*dc) } else { None }) else { return false };
        let times = self.spent_of(who).get("relentless-rage").copied().unwrap_or(0);
        self.spend(who, "relentless-rage", 1);
        let ok = self.who_check(who, "con", dc + 5 * times, true).is_some_and(|r| r.success == Some(true));
        if ok {
            self.fight_log(format!("{}: {}", self.who_name(who), crate::lang::tr_ui("relentless rage")));
        }
        ok
    }

    /// `target` was hurt by `by`: Dark One's Blessing when it dropped a foe, Retaliation when it
    /// still stands next to its attacker.
    pub(super) fn after_damage(&mut self, target: Who, by: Option<Who>) {
        let Some(by) = by.filter(|b| *b != target) else { return };
        let sides = self.fight.as_ref().map(|c| (c.fighter(by).map(|f| f.side), c.fighter(target).map(|f| f.side)));
        let foes = sides.is_some_and(|(a, b)| a.is_some() && b.is_some() && a != b);
        if !foes {
            return;
        }
        let (hp, _) = self.who_hp(target);
        if hp <= 0 {
            if let Some(((a, per), level)) = self.who_traits(by).and_then(|t| t.rider_at(|e| if let FeatureEffect::OnKillTempHp { ability, per_level } = e { Some((*ability, *per_level)) } else { None })) {
                let level = level as i32;
                let n = (self.who_mod(by, a) + per * level).max(1);
                self.gain_temp_hp(by, n);
                self.fight_log(format!("{}: {} {n}", self.who_name(by), crate::lang::tr_ui("temporary HP")));
            }
            return;
        }
        let current = self.fight.as_ref().is_some_and(|c| c.current().who == target);
        let free = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| self.may_react(f) && !f.down && !f.out);
        if current || !free || self.tiles_between(by, target) > 1 || !conditions::can_act(self.who_conditions(target)) {
            return;
        }
        if self.who_rider(target, |e| (*e == FeatureEffect::ReactionAttack).then_some(())).is_none() {
            return;
        }
        if let Some(spec) = self.melee_spec(target) {
            self.set_reacted(target);
            self.fight_log(format!("{}: {}", self.who_name(target), crate::lang::tr_ui("retaliates")));
            self.make_attack(target, by, &spec);
        }
    }

    // ----------------------------------------------------------------------------- saves

    /// A saving throw's mode from the saver's features: advantage on STR while raging.
    pub(super) fn class_save_mode(&self, who: Who, what: &str) -> Mode {
        let str_based = what.eq_ignore_ascii_case("str") || what.eq_ignore_ascii_case("save:str") || what.eq_ignore_ascii_case("athletics");
        if str_based && self.fx(who).rage > 0 {
            return Mode::Advantage;
        }
        // (Brave, Fey Ancestry: against a condition; Gnome Cunning: against magic.)
        let ability = crate::srd::Ability::parse(what.trim_start_matches("save:"));
        let traits = self.who_traits(who);
        let against = self.resolving.save_against.is_some_and(|c| traits.as_ref().is_some_and(|t| t.riders.iter().any(|e| matches!(e, FeatureEffect::SaveAdvantageAgainst { conditions } if conditions.contains(&c)))));
        let magic = self.resolving.magic_save && ability.is_some_and(|a| traits.as_ref().is_some_and(|t| t.riders.iter().any(|e| matches!(e, FeatureEffect::MagicSaves { abilities } if abilities.contains(&a)))));
        if against || magic {
            Mode::Advantage
        } else {
            Mode::Normal
        }
    }

    /// A failed saving throw: Bardic Inspiration's die when it would turn it, else Indomitable
    /// rolls it again. Returns the new record when one of them changed it.
    pub(super) fn rescue_save(&mut self, who: Who, rec: &crate::srd::RollRecord, again: impl FnOnce(&mut Game) -> Option<crate::srd::RollRecord>) -> Option<crate::srd::RollRecord> {
        if rec.success != Some(false) {
            return None;
        }
        let die = self.fx(who).inspiration;
        if die > 0 && rec.total + die as i64 >= rec.dc as i64 {
            let d = crate::srd::dice::die(die) as i64;
            if let Some(x) = self.fx_mut(who) {
                x.inspiration = 0;
            }
            let mut r = rec.clone();
            r.total += d;
            r.modifier += d;
            r.success = Some(r.total >= r.dc as i64);
            self.fight_log(format!("{}: {} +{d}", self.who_name(who), crate::lang::tr_ui("inspiration")));
            if let Some(last) = self.world.dice.rolls.last_mut() {
                *last = r.clone();
            }
            return Some(r);
        }
        let res = self.who_rider(who, |e| if let FeatureEffect::RerollSave { resource } = e { Some(resource.clone()) } else { None })?;
        if self.uses(who, &res).is_none_or(|u| u.0 < 1) {
            return None;
        }
        self.spend(who, &res, 1);
        self.fight_log(format!("{}: {}", self.who_name(who), crate::lang::tr_ui("indomitable")));
        again(self)
    }

    /// Whether `who` is a creature of one of `types` (`undead`); none listed: anyone is.
    fn of_types(&self, who: Who, types: &[String]) -> bool {
        types.is_empty() || self.who_block(who).is_some_and(|b| types.iter().any(|t| b.creature_type.to_ascii_lowercase().contains(t.as_str())))
    }

    // -------------------------------------------------------------------------------- AI

    /// The class actions of anyone the AI plays, a party member or a foe with a class: healing first (itself below half its
    /// hit points, an ally in reach below half, several badly hurt ones), then what makes foes run or cower (Turn Undead: one
    /// undead is enough, else two foes), Rage when foes are near, Patient Defense's dodge among several when badly hurt, then
    /// what helps its attack (Steady Aim when it attacks from where it stands, Reckless Attack while it is well, Sacred Weapon, Bardic
    /// Inspiration for an ally, Divine Spark when no foe is beside it), Action Surge when its attacks are spent and a foe is
    /// in reach, Martial Arts' and Flurry of Blows' strikes after attacking. (Dash, Disengage and Hide as a bonus action, Cunning
    /// Action: [`Game::bonus_basic`], where the AI walks.) True when it did one (the AI's step is over).
    pub(super) fn ai_class_step(&mut self, who: Who, side: Side) -> bool {
        let acts = self.class_acts(who);
        if acts.is_empty() {
            return false;
        }
        let Some(c) = &self.fight else { return false };
        let turn = c.turn.clone();
        let foes: Vec<Who> = c.order.iter().filter(|f| f.side != side && !f.out && !f.down).map(|f| f.who).collect();
        if foes.is_empty() {
            return false;
        }
        let allies: Vec<(Who, bool)> = c.order.iter().filter(|f| f.side == side && !f.out && f.who != who).map(|f| (f.who, f.down)).collect();
        let near = |g: &Game, tiles: i32| foes.iter().copied().filter(|f| g.tiles_between(who, *f) <= tiles).min_by_key(|f| g.who_hp(*f).0);
        let (hp, max) = self.who_hp(who);
        let hurt = |g: &Game, w: Who| {
            let (hp, max) = g.who_hp(w);
            hp * 2 < max && !g.cant_regain_hp(w)
        };
        // (The ally in reach that is worst off, by its share of hit points.)
        let patient = |g: &Game, tiles: i32| allies.iter().map(|a| a.0).filter(|w| g.tiles_between(who, *w) <= tiles && hurt(g, *w)).min_by_key(|w| g.who_hp(*w).0 * 1000 / g.who_hp(*w).1.max(1));
        let reach = |g: &Game, a: &ClassAct| match g.act_target(a) {
            ActTarget::Ally { tiles, .. } | ActTarget::Foe { tiles } | ActTarget::Tile { tiles } => tiles,
            ActTarget::Myself => 0,
        };
        let swings = turn.attacks_on();
        let mut acts = acts;
        acts.sort_by_key(|a| match &a.effect {
            ActEffect::Heal { .. } | ActEffect::HealPool | ActEffect::HealAllies { .. } | ActEffect::Power { heal: true, .. } => 0,
            ActEffect::AreaSave { .. } => 1,
            ActEffect::Rage | ActEffect::Basic { .. } => 2,
            _ => 3,
        });
        for a in &acts {
            if a.cost == ActCost::Reaction || self.class_act_ready(who, a).is_err() {
                continue;
            }
            let target = match &a.effect {
                ActEffect::Rage if near(self, 6).is_some() && self.concentration_of(who).is_none() => Some(who),
                ActEffect::Heal { .. } if hp * 2 < max => Some(who),
                ActEffect::HealPool | ActEffect::Power { heal: true, .. } if hurt(self, who) => Some(who),
                ActEffect::HealPool | ActEffect::Power { heal: true, .. } => patient(self, reach(self, a)),
                // (Worth it when half of what it gives is needed, or someone lies at 0.)
                ActEffect::HealAllies { feet, per_level } => {
                    let tiles = (*feet / 5) as i32;
                    let within: Vec<Who> = std::iter::once(who).chain(allies.iter().map(|x| x.0)).filter(|w| self.tiles_between(who, *w) <= tiles && !self.cant_regain_hp(*w)).collect();
                    let missing: i32 = within.iter().map(|w| { let (hp, max) = self.who_hp(*w); (max / 2 - hp).max(0) }).sum();
                    (missing * 2 >= per_level * a.level.max(1) as i32 || (missing > 0 && within.iter().any(|w| self.who_hp(*w).0 <= 0))).then_some(who)
                }
                ActEffect::AreaSave { feet, condition, types, single, .. } => {
                    let tiles = (*feet / 5) as i32;
                    let caught: Vec<Who> = foes.iter().copied().filter(|w| self.tiles_between(who, *w) <= tiles && self.of_types(*w, types) && !conditions::has(self.who_conditions(*w), *condition) && !self.immune_to_condition(*w, *condition)).collect();
                    // (Of an action that asks for nobody in particular, two at least; the strongest where it takes one.)
                    let enough = *single || !types.is_empty() || caught.len() >= 2 || a.cost != ActCost::Action;
                    if enough { caught.into_iter().max_by_key(|w| self.who_hp(*w).0).map(|w| if *single { w } else { who }) } else { None }
                }
                ActEffect::Basic { act } if act.split(',').any(|x| x.trim() == "dodge") && hp * 2 < max && foes.iter().filter(|f| self.tiles_between(who, **f) <= 1).count() >= 2 => Some(who),
                ActEffect::GiveDie { .. } => allies.iter().filter(|x| !x.1).map(|x| x.0).filter(|w| self.tiles_between(who, *w) <= reach(self, a) && self.fx(*w).inspiration == 0).max_by_key(|w| self.who_hp(*w).0),
                ActEffect::WeaponBuff { .. } if swings && near(self, 1).is_some() && self.fx(who).weapon_buff.1 == 0 => Some(who),
                ActEffect::Reckless if swings && !turn.attacked && hp * 2 > max && near(self, 1).is_some() && self.attack_specs(who).iter().any(|s| !s.ranged && s.ability.is_none_or(|x| x == Ability::Str)) => Some(who),
                ActEffect::TempHp { .. } if a.cost != ActCost::Action && near(self, 6).is_some() && self.temp_hp_of(who) == 0 => Some(who),
                // (With the action: when nobody is beside it to strike, or it does far more than a blow, Quivering Palm.)
                ActEffect::Power { heal: false, dice, .. } if a.cost != ActCost::Action || near(self, 1).is_none() || super::ai_cast::average(crate::skills::dice_at(dice, a.level).unwrap_or("")) >= 25 => near(self, reach(self, a)),
                ActEffect::SteadyAim if self.ai_aims(who, &foes) => Some(who),
                ActEffect::ExtraAction if turn.action && turn.attacks_left == 0 && near(self, 1).is_some() => Some(who),
                // (Bonus strikes once the Attack action's attacks are made; no Frenzy: its exhaustion.)
                ActEffect::UnarmedStrikes { .. } if turn.attacked && turn.attacks_left == 0 => near(self, 1),
                _ => None,
            };
            if let Some(t) = target {
                if self.use_class_act(&a.id, t).is_ok() {
                    return true;
                }
            }
        }
        false
    }
}

/// What [`Game::lay_effect`] lays on a target: the condition, how long, what more ([`crate::srd::Aftermath`]) and the save it
/// failed by `missed_by`.
pub(super) struct Laid<'a> {
    /// None: only what comes with it (a mummy's curse).
    pub condition: Option<Condition>,
    /// 0 = until it ends.
    pub rounds: u32,
    pub until: conditions::LastsUntil,
    pub escape_dc: i32,
    pub after: &'a crate::srd::Aftermath,
    pub save: Option<Ability>,
    pub dc: i32,
    /// What it is known by (`action:Constrict`, `act:Turn Undead`); "" = by nothing (then only the conditions are laid).
    pub source: &'a str,
    pub missed_by: i64,
}

impl Game {
    /// The class action with which `who` takes `what` (`dash`, `disengage`, `hide`) as a bonus action now (Cunning Action, Step
    /// of the Wind): one that costs nothing more first, then one with a use left.
    pub(super) fn bonus_basic(&self, who: Who, what: &str) -> Option<String> {
        let mut acts = self.class_acts(who);
        acts.retain(|a| a.cost == ActCost::Bonus && matches!(&a.effect, ActEffect::Basic { act } if act.split(',').any(|x| x.trim() == what)) && self.class_act_ready(who, a).is_ok());
        acts.sort_by_key(|a| !a.resource.is_empty());
        acts.into_iter().next().map(|a| a.id)
    }

    /// [`Self::bonus_basic`], taken. True when it had one.
    pub(super) fn ai_bonus_basic(&mut self, who: Who, what: &str) -> bool {
        self.bonus_basic(who, what).is_some_and(|id| self.use_class_act(&id, who).is_ok())
    }

    /// The last of an AI turn, its attacks made or nobody in reach: thieves' tools with the bonus action still left (Fast
    /// Hands) on a found trap, for the party's side, or, when it could attack nobody, on the lock of a door or gate in its way
    /// (no chest). Only where its average roll does it. True when it tried.
    pub(super) fn ai_tools_step(&mut self, who: Who, side: Side) -> bool {
        let Some(act) = self.class_acts(who).into_iter().find(|a| a.effect == ActEffect::Tools && self.class_act_ready(who, a).is_ok()) else { return false };
        let attacked = self.fight.as_ref().is_some_and(|c| c.turn.attacked);
        let average = 10 + self.check_bonus(who, "dex:thieves-tools") as i32;
        let tile = self.tools_jobs(who).into_iter().find_map(|(job, tiles)| {
            let worth = match &job {
                ToolsJob::Trap(_, spec) => side == Side::Party && average >= spec.disarm_dc,
                ToolsJob::Lock(uid) => {
                    let i = self.uid_index(*uid)?;
                    !attacked && self.loaded.entities[i].solid && !self.is_container(i) && self.active_lock(i).is_some_and(|l| average >= l.pick_dc as i32 && l.on_unlock != crate::defs::OnUnlock::Nothing)
                }
            };
            tiles.first().copied().filter(|_| worth)
        });
        tile.is_some_and(|t| self.use_class_act_at(&act.id, who, Some(t)).is_ok())
    }

    /// Whether the AI's Steady Aim costs `who` nothing: its attack is still to come and it would make it from where it
    /// stands (a throw it may leave for a blow, a shooter with a foe beside it steps away, two weapons want the bonus action).
    fn ai_aims(&self, who: Who, foes: &[Who]) -> bool {
        let Some(t) = self.fight.as_ref().map(|c| &c.turn) else { return false };
        if t.action || t.attacks_left == 0 || t.ai_walked || t.hopped || !self.offhand_specs(who).is_empty() {
            return false;
        }
        let specs = self.attack_specs(who);
        let pressed = foes.iter().any(|f| self.who_dist(who, *f) <= 1 && conditions::can_act(self.who_conditions(*f)));
        if pressed && specs.iter().all(|s| s.ranged) {
            return false;
        }
        foes.iter().any(|f| specs.iter().any(|s| !s.thrown && self.can_attack(who, *f, s).is_ok()))
    }
}

/// Rolls dice ("1d10"; empty = 0).
pub(super) fn roll_or_zero(dice: &str) -> i32 {
    if dice.trim().is_empty() {
        return 0;
    }
    crate::srd::Expr::parse(dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32
}

/// Half of `parts` together, rounded down once (not each part by itself: 7 and 7 leave 7, the odd ones first in the list
/// keep the point).
pub(super) fn halve_whole(parts: &mut [(i32, Option<DamageType>)]) {
    let mut left = parts.iter().map(|p| p.0.max(0)).sum::<i32>() / 2 - parts.iter().map(|p| p.0.max(0) / 2).sum::<i32>();
    for p in parts.iter_mut() {
        let odd = p.0.max(0) % 2;
        p.0 = p.0.max(0) / 2;
        if odd == 1 && left > 0 {
            (p.0, left) = (p.0 + 1, left - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uncanny Dodge halves an attack's damage as a whole, rounded down (SRD 5.2.1).
    #[test]
    fn a_dodged_hit_loses_half_of_all_its_damage() {
        let half = |parts: &[i32]| {
            let mut p: Vec<(i32, Option<DamageType>)> = parts.iter().map(|n| (*n, None)).collect();
            halve_whole(&mut p);
            p.iter().map(|x| x.0).collect::<Vec<_>>()
        };
        assert_eq!((half(&[7, 7]), half(&[7]), half(&[8, 5, 3]), half(&[1]), half(&[0, 9])), (vec![4, 3], vec![3], vec![4, 3, 1], vec![0], vec![0, 4]));
    }

    #[test]
    fn healing_class_actions_work_outside_fights() {
        let yes = [ActEffect::Heal { dice: "1d10".into(), per_level: 1 }, ActEffect::HealPool, ActEffect::HealAllies { feet: 30, per_level: 5 }, ActEffect::Script { function: "f".into() }];
        let no = [ActEffect::Rage, ActEffect::ExtraAction, ActEffect::Reckless, ActEffect::UnarmedStrikes { count: 2 }, ActEffect::TempHp { dice: String::new(), per_level: 1 }];
        assert!(yes.iter().all(Game::works_outside));
        assert!(!no.iter().any(Game::works_outside));
    }
}
