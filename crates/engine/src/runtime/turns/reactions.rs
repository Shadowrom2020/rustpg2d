//! Reactions in fights (the SRD's *Reactions*): the hero and every party member the player plays (0.44) are asked
//! when one is possible (Options › Gameplay › Reactions: *Ask*, one option for the whole party), or the game decides
//! by rule (*Automatic*, and always for summoned creatures and monsters). On a hit: the *Shield* spell (+5 AC for a
//! round) or a monster's Parry (+AC against a melee hit) when that turns the hit into a miss,
//! Uncanny Dodge (half damage), Deflect Missiles. After the hero was hurt: *Hellish Rebuke* at the
//! attacker. An asked reaction holds the attack (`PendingReact`) until the window's answer
//! resumes it; opportunity attacks are reactions too, made by rule (`turns/walking.rs`).

use super::menu::{MenuKind, MenuPick, MenuRow};
use super::{AttackSpec, Game, Who};
use crate::classes::FeatureEffect;
use crate::lang::tr_ui;
use crate::srd::combat::AttackRoll;
use crate::srd::conditions;

/// A reaction (or none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum ReactChoice {
    Pass,
    Shield,
    Parry,
    UncannyDodge,
    Deflect,
    HellishRebuke,
    Counterspell,
    Smite,
    /// A smite spell (`SpellCast::AfterHit`: Divine Smite, Shining Smite) after the hero's melee
    /// hit: the offered one of this index ([`super::Combat::smite_spells`]).
    SmiteSpell(u8),
    /// Superior Hunter's Defense: resistance to a type of the damage until the turn ends.
    HuntersDefense,
}

impl ReactChoice {
    pub(in crate::runtime) fn label(self) -> &'static str {
        match self {
            ReactChoice::Pass => "No reaction",
            ReactChoice::Shield => "Shield",
            ReactChoice::Parry => "Parry",
            ReactChoice::UncannyDodge => "Uncanny Dodge",
            ReactChoice::Deflect => "Deflect Missiles",
            ReactChoice::HellishRebuke => "Hellish Rebuke",
            ReactChoice::Counterspell => "Counterspell",
            ReactChoice::Smite => "Divine Smite",
            ReactChoice::SmiteSpell(_) => "Smite spell",
            ReactChoice::HuntersDefense => "Superior Hunter's Defense",
        }
    }

    /// The status / autoplay name.
    pub(in crate::runtime) fn id(self) -> &'static str {
        match self {
            ReactChoice::Pass => "pass",
            ReactChoice::Shield => "shield",
            ReactChoice::Parry => "parry",
            ReactChoice::UncannyDodge => "uncanny_dodge",
            ReactChoice::Deflect => "deflect",
            ReactChoice::HellishRebuke => "hellish_rebuke",
            ReactChoice::Counterspell => "counterspell",
            ReactChoice::Smite => "smite",
            ReactChoice::SmiteSpell(_) => "smite_spell",
            ReactChoice::HuntersDefense => "hunters_defense",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            ReactChoice::Pass => "Keep your reaction",
            ReactChoice::Shield => "+5 AC until your next turn: the hit misses",
            ReactChoice::Parry => "+AC against this melee attack",
            ReactChoice::UncannyDodge => "Half the damage",
            ReactChoice::HuntersDefense => "Resistance to the damage until the turn ends",
            ReactChoice::Deflect => "Less damage from the missile",
            ReactChoice::HellishRebuke => "Fire at the attacker, DEX save for half",
            ReactChoice::Counterspell => "Stop the spell being cast (a slot)",
            ReactChoice::Smite => "2d8 radiant or more (a slot)",
            ReactChoice::SmiteSpell(_) => "Its damage joins the hit (a slot, your bonus action)",
        }
    }
}

/// Where an asked reaction holds the attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReactWhen {
    /// After the roll hit (Shield, Uncanny Dodge…).
    Hit,
    /// After the damage (Hellish Rebuke at the attacker).
    Hurt,
    /// A spell being cast (Counterspell).
    Cast,
    /// The hero's own melee hit (Divine Smite).
    Smite,
}

/// Whether a melee hit is smitten: no, waiting for the hero, Divine Smite with this slot, or a
/// smite spell at this slot (0: cast without a slot, Paladin's Smite).
pub(super) enum SmiteNow {
    No,
    Wait,
    Yes(u32),
    Spell(String, u32),
}

/// A spell held for the hero's Counterspell: what it would do.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct PendingCast {
    pub(super) spell: String,
    pub(super) slot: u32,
    pub(super) targets: Vec<Who>,
    pub(super) point: crate::path::TilePos,
    /// The mode it is cast in (`SpellPart::Mode`).
    pub(super) mode: usize,
}

/// An attack held for the hero's answer.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct PendingReact {
    pub(super) when: ReactWhen,
    pub(super) who: Who,
    pub(super) target: Who,
    pub(super) spec: AttackSpec,
    pub(super) roll: Option<AttackRoll>,
    pub(super) logged: String,
    /// The choices offered (status `react=`).
    pub(super) options: Vec<ReactChoice>,
    /// The spell held (Counterspell).
    pub(super) cast: Option<PendingCast>,
    /// The target's reaction already decided (a hit held for Divine Smite).
    pub(super) react: Option<ReactChoice>,
}

/// What a reactor does now: nothing possible, waits for the hero's answer, or this one.
pub(super) enum ReactNow {
    None,
    Wait,
    Use(ReactChoice),
}

impl Game {
    /// Whether the hero is asked (Options › Gameplay › Reactions: Ask) for its reactions; while
    /// one is asked, a second one is decided by rule.
    fn asks_reactions(&self) -> bool {
        !self.settings.auto_reactions && self.fight.as_ref().is_some_and(|c| c.pending_react.is_none() && c.pending_blow.is_none())
    }

    /// Whether the player decides `who`'s reactions (when asked at all): the hero, or a party member the player plays
    /// (0.44; not a summoned creature, nor one whose turns autoplay's `turn ai NAME on` gave to the AI, the hero's too).
    fn players_reactor(&self, who: Who) -> bool {
        (who == Who::HERO && !self.turns.hero_ai) || self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.side == super::Side::Party && !f.ai) && self.who_index(who).is_some_and(|i| self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.ai))
    }

    /// `who` can react now: its reaction unused, standing, able to act.
    fn reaction_free(&self, who: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| self.may_react(f) && !f.down && !f.out) && conditions::can_act(self.who_conditions(who))
    }

    /// The lowest slot `who` can cast spell `id` with now (None = it can't).
    fn reaction_slot(&self, who: Who, id: &str) -> Option<u32> {
        self.cast_options(who).into_iter().filter(|(s, _)| s == id).map(|(_, l)| l).min()
    }

    /// Spends `who`'s reaction and logs it.
    fn react_log(&mut self, who: Who, c: ReactChoice) {
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {} ({})", tr_ui(c.label()), tr_ui("reaction")));
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.reacted = true;
        }
    }

    /// Casts reaction spell `id` of `who`'s at `targets` with its lowest slot.
    fn cast_reaction(&mut self, who: Who, id: &str, c: ReactChoice, targets: &[Who]) -> bool {
        let (Some(slot), Some(d)) = (self.reaction_slot(who, id), self.project.db.spell(id).cloned()) else { return false };
        if self.monster_casting(who).is_some() {
            let _ = self.monster_pay(who, id, slot);
        } else if slot >= 1 {
            self.spend_slot(who, slot);
        }
        self.react_log(who, c);
        self.resolve_spell(who, &d, slot, targets, None);
        true
    }

    /// Holds the attack and asks the hero (the Reaction window).
    fn ask_reaction(&mut self, mut p: PendingReact, options: &[ReactChoice]) {
        // (A smite spell's row says its name and slot: "Divine Smite (no slot)", "Shining Smite (slot 2)".)
        let smite_spells = self.fight.as_ref().map_or(Vec::new(), |c| c.smite_spells.clone());
        let label = |c: &ReactChoice| match c {
            ReactChoice::SmiteSpell(k) => smite_spells.get(*k as usize).map_or_else(|| tr_ui(c.label()).into_owned(), |(id, slot)| self.smite_name(id, *slot)),
            _ => tr_ui(c.label()).into_owned(),
        };
        // (Cast without a slot: Paladin's Smite.)
        let detail = |c: &ReactChoice| match c {
            ReactChoice::SmiteSpell(k) if smite_spells.get(*k as usize).is_some_and(|x| x.1 == 0) => tr_ui("Its damage joins the hit (no slot, your bonus action)").into_owned(),
            _ => tr_ui(c.detail()).into_owned(),
        };
        let mut rows: Vec<MenuRow> = options.iter().map(|c| MenuRow { label: label(c), detail: detail(c), why: None, pick: MenuPick::React(*c) }).collect();
        rows.push(MenuRow { label: tr_ui(ReactChoice::Pass.label()).into_owned(), detail: tr_ui(ReactChoice::Pass.detail()).into_owned(), why: None, pick: MenuPick::React(ReactChoice::Pass) });
        p.options = options.to_vec();
        let (when, attacker) = (p.when, p.who);
        if let Some(c) = &mut self.fight {
            c.pending_react = Some(p);
        }
        match when {
            // (Hurt by a blow still to land: asked when it lands, `shown.rs`.)
            ReactWhen::Hurt if self.holding() => self.show(crate::runtime::shown::Show::Ask(MenuKind::Reaction, rows)),
            // (About an attack's hit: asked before its swing, which starts on the answer.)
            ReactWhen::Hit | ReactWhen::Smite => {
                self.ask_before_blow(attacker);
                self.open_fight_menu(MenuKind::Reaction, rows);
            }
            _ => {
                self.open_fight_menu(MenuKind::Reaction, rows);
            }
        }
    }

    /// `target` was hit by `who`: its reactions (the hero asked; by rule the first: Shield or
    /// Parry when they turn the hit into a miss, else Deflect Missiles or Uncanny Dodge).
    pub(super) fn hit_reaction(&mut self, who: Who, target: Who, spec: &AttackSpec, roll: &AttackRoll, logged: &str) -> ReactNow {
        if !self.reaction_free(target) {
            return ReactNow::None;
        }
        let mut options = Vec::new();
        // (A natural 20 hits whatever the AC.)
        let natural = roll.d20 == 20;
        if !natural && roll.total < roll.ac + 5 && self.reaction_slot(target, "shield").is_some() {
            options.push(ReactChoice::Shield);
        }
        let parry = if target == Who::HERO { 0 } else { self.who_block(target).map_or(0, |b| b.parry()) };
        if parry > 0 && !spec.ranged && !spec.spell && !natural && roll.total < roll.ac + parry && self.can_see(target, who) {
            options.push(ReactChoice::Parry);
        }
        if !spec.spell && spec.ranged && self.who_rider(target, |e| matches!(e, FeatureEffect::ReactionReduceRanged { .. }).then_some(())).is_some() {
            options.push(ReactChoice::Deflect);
        }
        // (Any attack roll that hits, a spell's too.)
        if self.who_rider(target, |e| (*e == FeatureEffect::ReactionHalveDamage).then_some(())).is_some() {
            let seen = !self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.hidden) && !conditions::rules(self.who_conditions(who)).invisible;
            if seen {
                options.push(ReactChoice::UncannyDodge);
            }
        }
        if self.who_rider(target, |e| (*e == FeatureEffect::ReactionResistDamage).then_some(())).is_some() {
            options.push(ReactChoice::HuntersDefense);
        }
        if options.is_empty() {
            return ReactNow::None;
        }
        // (A spell attack goes on at once: by rule.)
        if self.players_reactor(target) && !spec.spell && self.asks_reactions() {
            self.ask_reaction(PendingReact { when: ReactWhen::Hit, who, target, spec: spec.clone(), roll: Some(*roll), logged: logged.to_string(), options: Vec::new(), cast: None, react: None }, &options);
            return ReactNow::Wait;
        }
        ReactNow::Use(options[0])
    }

    /// `target` (the hero, a party member the player plays) was hurt by `who`: Hellish Rebuke at it when it can cast it.
    pub(super) fn hurt_reaction(&mut self, who: Who, target: Who) {
        if !self.players_reactor(target) || who == target || !self.reaction_free(target) || self.who_hp(target).0 <= 0 || self.reaction_slot(target, "hellish-rebuke").is_none() {
            return;
        }
        let range = self.project.db.spell("hellish-rebuke").map_or(12, |d| d.range.tiles().max(1));
        if self.who_dist(target, who) > range || !self.can_see(target, who) || self.fight.as_ref().and_then(|c| c.fighter(who)).is_none_or(|f| f.out || f.down) {
            return;
        }
        if self.asks_reactions() {
            self.ask_reaction(PendingReact { when: ReactWhen::Hurt, who, target, spec: AttackSpec::default(), roll: None, logged: String::new(), options: Vec::new(), cast: None, react: None }, &[ReactChoice::HellishRebuke]);
            return;
        }
        self.cast_reaction(target, "hellish-rebuke", ReactChoice::HellishRebuke, &[who]);
    }

    /// A reaction raising the AC against this hit (Shield, Parry): true when the hit misses now.
    pub(super) fn ac_reaction(&mut self, target: Who, c: ReactChoice, roll: &AttackRoll) -> bool {
        let bonus = match c {
            ReactChoice::Shield => {
                if !self.cast_reaction(target, "shield", c, &[target]) {
                    return false;
                }
                5
            }
            ReactChoice::Parry => {
                self.react_log(target, c);
                self.who_block(target).map_or(0, |b| b.parry())
            }
            _ => return false,
        };
        roll.d20 != 20 && roll.total < roll.ac + bonus
    }

    /// The Reaction window's answer: the held attack goes on with it.
    pub(super) fn resume_reaction(&mut self, c: ReactChoice) {
        let Some(p) = self.fight.as_mut().and_then(|f| f.pending_react.take()) else { return };
        if let Some(f) = self.fight.as_mut().filter(|f| f.menu.as_ref().is_some_and(|m| m.kind == MenuKind::Reaction)) {
            f.menu = None;
        }
        match p.when {
            ReactWhen::Hit => {
                let Some(roll) = p.roll else { return };
                // (Asked before the swing, which starts now: what the blow does is seen when it lands, `shown.rs`.)
                self.after_blow(p.who, p.target, |g| g.land_attack(p.who, p.target, &p.spec, roll, p.logged, c));
            }
            ReactWhen::Hurt => {
                if c == ReactChoice::HellishRebuke {
                    self.cast_reaction(p.target, "hellish-rebuke", c, &[p.who]);
                }
            }
            ReactWhen::Smite => {
                let Some(roll) = p.roll else { return };
                if let Some(f) = &mut self.fight {
                    f.smite_decided = Some(c);
                }
                // (A Shield or Parry already took its turn: not again.)
                let react = p.react.filter(|r| !matches!(r, ReactChoice::Shield | ReactChoice::Parry)).unwrap_or(ReactChoice::Pass);
                self.after_blow(p.who, p.target, |g| g.land_attack(p.who, p.target, &p.spec, roll, p.logged, react));
            }
            ReactWhen::Cast => {
                let Some(cast) = p.cast else { return };
                let Some(d) = self.project.db.spell(&cast.spell).map(|d| d.in_mode(cast.mode)) else { return };
                let countered = c == ReactChoice::Counterspell && self.do_counter(p.target, p.who, &d, cast.slot);
                if !countered {
                    self.resolve_spell(p.who, &d, cast.slot, &cast.targets, Some(cast.point));
                }
            }
        }
    }

    /// After `who`'s melee weapon hit: Divine Smite with its lowest slot (the hero is asked; by
    /// rule a critical hit is smitten).
    pub(super) fn smite_check(&mut self, who: Who, target: Who, spec: &AttackSpec, roll: &AttackRoll, logged: &str, react: ReactChoice) -> SmiteNow {
        if spec.ranged || spec.spell {
            return SmiteNow::No;
        }
        let feature = self.who_rider(who, |e| matches!(e, FeatureEffect::Smite { .. }).then_some(())).and_then(|_| self.lowest_slot(who, 1));
        // (The hero's answer: about the smite spells offered when it was asked.)
        let decided = self.fight.as_mut().and_then(|c| c.smite_decided.take());
        let spells = match (decided, &self.fight) {
            (Some(_), Some(c)) => c.smite_spells.clone(),
            _ => self.smite_spells_of(who),
        };
        if feature.is_none() && spells.is_empty() {
            return SmiteNow::No;
        }
        let chosen = |c: ReactChoice| match (c, feature) {
            (ReactChoice::Smite, Some(slot)) => SmiteNow::Yes(slot),
            (ReactChoice::SmiteSpell(k), _) => spells.get(k as usize).map_or(SmiteNow::No, |(id, slot)| SmiteNow::Spell(id.clone(), *slot)),
            _ => SmiteNow::No,
        };
        if let Some(d) = decided {
            return chosen(d);
        }
        if self.players_reactor(who) && self.asks_reactions() {
            let mut options: Vec<ReactChoice> = feature.iter().map(|_| ReactChoice::Smite).collect();
            options.extend((0..spells.len().min(u8::MAX as usize)).map(|k| ReactChoice::SmiteSpell(k as u8)));
            if let Some(c) = &mut self.fight {
                c.smite_spells = spells.clone();
            }
            self.ask_reaction(PendingReact { when: ReactWhen::Smite, who, target, spec: spec.clone(), roll: Some(*roll), logged: logged.to_string(), options: Vec::new(), cast: None, react: Some(react) }, &options);
            return SmiteNow::Wait;
        }
        // (By rule: a critical hit is smitten, Divine Smite first.)
        if !roll.crit {
            return SmiteNow::No;
        }
        chosen(if feature.is_some() { ReactChoice::Smite } else { ReactChoice::SmiteSpell(0) })
    }

    /// The smite spells `who` can cast right after its melee hit now (`SpellCast::AfterHit`: on its
    /// own turn, its bonus action free), one row each: cast without a slot when a feature allows it
    /// (Paladin's Smite: slot 0), else with its lowest slot (a slot allowed this turn).
    fn smite_spells_of(&self, who: Who) -> Vec<(String, u32)> {
        let Some(c) = self.fight.as_ref() else { return Vec::new() };
        if c.current().who != who || c.turn.bonus {
            return Vec::new();
        }
        let after_hit = |id: &str| self.project.db.spell(id).is_some_and(|d| d.casting == crate::skills::SpellCast::AfterHit && d.level >= 1);
        let mut out: Vec<(String, u32)> = self.free_casts(who).into_iter().map(|(id, _)| id).filter(|id| after_hit(id)).map(|id| (id, 0)).collect();
        if !c.turn.slot_spent {
            let mut slotted: Vec<(String, u32)> = self.cast_options(who).into_iter().filter(|(id, l)| *l >= 1 && after_hit(id)).collect();
            slotted.sort_by_key(|(_, l)| *l);
            for (id, l) in slotted {
                if !out.iter().any(|(x, _)| *x == id) {
                    out.push((id, l));
                }
            }
        }
        out
    }

    /// The spells `who`'s features cast without a slot that have a use left now (an action
    /// casting a spell, `ActEffect::Spell`, with a resource: Paladin's Smite, Magic Initiate),
    /// with the action's id.
    pub(super) fn free_casts(&self, who: Who) -> Vec<(String, String)> {
        if self.raging(who) {
            return Vec::new();
        }
        self.who_traits(who)
            .map_or(Vec::new(), |t| t.acts)
            .into_iter()
            .filter(|a| !a.resource.is_empty() && self.uses(who, &a.resource).is_some_and(|(left, _)| left >= a.spend.max(1) as i32))
            .filter_map(|a| if let crate::classes::ActEffect::Spell { spell, .. } = &a.effect { Some((spell.clone(), a.id.clone())) } else { None })
            .collect()
    }

    /// A smite spell's name with its slot ("Shining Smite (slot 2)", "Divine Smite (no slot)").
    fn smite_name(&self, id: &str, slot: u32) -> String {
        let name = self.project.db.spell(id).map_or(id.to_string(), |d| crate::lang::tr(&d.name));
        if slot == 0 {
            format!("{name} ({})", tr_ui("no slot"))
        } else {
            format!("{name} ({} {slot})", tr_ui("slot"))
        }
    }

    /// A smite spell cast after `who`'s hit at `slot`: the slot and the bonus action spent, its
    /// line in the log, its damage parts rolled (doubled on a critical hit).
    pub(super) fn smite_spell_damage(&mut self, who: Who, target: Who, id: &str, slot: u32, crit: bool) -> Vec<(i32, Option<crate::srd::DamageType>)> {
        let Some(d) = self.project.db.spell(id).cloned() else { return Vec::new() };
        // (`Only`: Divine Smite's 1d8 more against Fiends and Undead.)
        let gates = d.parts_for(&self.who_kind(target), self.who_hp(target).0);
        if slot == 0 {
            // (Without a slot: a use of the feature that allows it, Paladin's Smite.)
            if let Some((_, act)) = self.free_casts(who).into_iter().find(|(s, _)| s == id) {
                let resource = self.who_traits(who).and_then(|t| t.acts.into_iter().find(|a| a.id == act)).map(|a| a.resource).unwrap_or_default();
                self.pay_class_resource(who, &resource);
            }
        } else if self.monster_casting(who).is_some() {
            let _ = self.monster_pay(who, id, slot);
        } else {
            self.spend_slot(who, slot);
        }
        if let Some(c) = &mut self.fight {
            c.turn.bonus = true;
            c.turn.slot_spent |= slot > 0;
            c.smite_spells.clear();
        }
        let lvl = self.scale_level(who, &d, slot);
        let mut out = Vec::new();
        let mut total = 0;
        for (p, on) in d.parts.iter().zip(gates) {
            if let (crate::skills::SpellPart::Damage { by_level, damage_type }, true) = (p, on) {
                let Some(x) = crate::skills::dice_at(by_level, lvl).map(|x| self.spell_dice(who, x)) else { continue };
                let x = if crit { crate::srd::combat::crit_dice(&x) } else { x };
                let n = crate::srd::Expr::parse(&x).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0)).unwrap_or(0) as i32;
                total += n;
                out.push((n, *damage_type));
            }
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {} +{total}", self.smite_name(id, slot)));
        out
    }

    /// The rest of a smite spell after the hit's damage: its conditions and buffs on `target`,
    /// concentration (its damage came with the hit).
    pub(super) fn smite_spell_rest(&mut self, who: Who, target: Who, id: &str, slot: u32) {
        let Some(d) = self.project.db.spell(id).cloned() else { return };
        // (Its damage came with the hit; a `Repeat`'s burning still reads it, Searing Smite.)
        self.resolving.smite_rest = true;
        self.resolve_spell(who, &d, slot, &[target], None);
        self.resolving.smite_rest = false;
    }

    /// The counterspell `who` can cast now: its id and lowest slot.
    fn counter_of(&self, who: Who) -> Option<(String, u32)> {
        self.cast_options(who).into_iter().filter(|(id, _)| self.project.db.spell(id).is_some_and(|d| d.casting == crate::skills::SpellCast::Reaction && d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Counter)))).min_by_key(|x| x.1)
    }

    /// `caster` casts spell `d` at `slot`: a foe in range that sees it may counter it (the hero
    /// is asked; by rule a spell of 1st level or higher is countered). True when the spell is
    /// stopped or held for the answer.
    pub(super) fn counter_spell(&mut self, caster: Who, d: &crate::skills::SpellDef, slot: u32, targets: &[Who], point: crate::path::TilePos) -> bool {
        if d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Counter)) {
            return false;
        }
        let Some(c) = &self.fight else { return false };
        let side = c.fighter(caster).map(|f| f.side);
        let foes: Vec<Who> = c.order.iter().filter(|f| Some(f.side) != side && !f.out && !f.down).map(|f| f.who).collect();
        for w in foes {
            let Some((id, _)) = self.counter_of(w) else { continue };
            let range = self.project.db.spell(&id).map_or(12, |s| s.range.tiles().max(1));
            if !self.reaction_free(w) || self.who_dist(w, caster) > range || !self.can_see(w, caster) {
                continue;
            }
            if self.players_reactor(w) && self.asks_reactions() {
                let cast = PendingCast { spell: d.id.clone(), slot, targets: targets.to_vec(), point, mode: self.resolving.mode };
                self.ask_reaction(PendingReact { when: ReactWhen::Cast, who: caster, target: w, spec: AttackSpec::default(), roll: None, logged: String::new(), options: Vec::new(), cast: Some(cast), react: None }, &[ReactChoice::Counterspell]);
                return true;
            }
            if d.level == 0 {
                continue;
            }
            return self.do_counter(w, caster, d, slot);
        }
        false
    }

    /// `w` casts its Counterspell at `caster`'s spell `d` (cast at `slot`): it stops a spell of
    /// its own slot's level or lower, a higher one with a check against DC 10 + the level. True
    /// when the spell is stopped.
    fn do_counter(&mut self, w: Who, caster: Who, d: &crate::skills::SpellDef, slot: u32) -> bool {
        let Some((id, cslot)) = self.counter_of(w) else { return false };
        if self.monster_casting(w).is_some() {
            let _ = self.monster_pay(w, &id, cslot);
        } else if cslot >= 1 {
            self.spend_slot(w, cslot);
        }
        self.react_log(w, ReactChoice::Counterspell);
        // (SRD 5.2.1: the caster makes a Constitution save against the counterspeller's DC; on a
        // failure the spell dissipates and its slot isn't spent.)
        let dc = self.spell_dc(w);
        self.resolving.magic_save = true;
        let saved = self.who_check(caster, "con", dc, true).is_some_and(|r| r.success == Some(true));
        self.resolving.magic_save = false;
        let stopped = !saved;
        let name = self.who_name(caster);
        let spell = crate::lang::tr(&d.name).to_string();
        self.fight_log(format!("{name}: {spell} {}", crate::lang::tr_ui(if stopped { "is countered" } else { "goes on" })));
        if stopped && slot >= 1 && self.monster_casting(caster).is_none() {
            self.recover_slot(caster, slot);
        }
        stopped
    }

    /// Who is asked about the reaction held now: the one hit, hurt or seeing a spell cast, the attacker for its own
    /// smite.
    pub(in crate::runtime) fn reactor(&self) -> Option<Who> {
        let p = self.fight.as_ref()?.pending_react.as_ref()?;
        Some(if p.when == ReactWhen::Smite { p.who } else { p.target })
    }

    /// The Reaction window's title: "Reaction", with the party member's name when it isn't the hero's (0.44).
    pub(in crate::runtime) fn reaction_title(&self) -> String {
        match self.reactor() {
            Some(w) if !w.is_hero() => tr_ui("Reaction: {}").replacen("{}", &self.who_name(w), 1),
            _ => tr_ui("Reaction").into_owned(),
        }
    }

    /// Status `react=`: the reactions asked now (`shield|pass`), `@NAME` after them when a party member is asked
    /// (`shield|pass@lin`), `-` when none.
    pub(in crate::runtime) fn react_status(&self) -> String {
        let Some(p) = self.fight.as_ref().and_then(|c| c.pending_react.as_ref()) else { return "-".into() };
        let rows = p.options.iter().map(|c| c.id()).chain(["pass"]).collect::<Vec<_>>().join("|");
        match self.reactor() {
            Some(w) if !w.is_hero() => format!("{rows}@{}", self.who_key(w)),
            _ => rows,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::srd::{FeatureKind, StatBlock, StatFeature};

    #[test]
    fn parry_reads_the_reaction_text() {
        let mut b = StatBlock::default();
        assert_eq!(b.parry(), 0);
        b.features.push(StatFeature { kind: FeatureKind::Reaction, name: "Parry".into(), text: "The knight adds 2 to its AC against one melee attack that would hit it.".into() });
        assert_eq!(b.parry(), 2);
        b.features[0].kind = FeatureKind::Action;
        assert_eq!(b.parry(), 0);
    }
}
