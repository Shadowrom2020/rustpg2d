//! The choice window over the action bar: Cast lists the spells (each slot level it can cast,
//! greyed with the reason when it can't), Class the class actions, Attack with a weapon that can
//! also be thrown asks whether to strike or throw, a finishing blow in melee whether to kill or
//! knock out. Keys, mouse and autoplay (`turn menu`, `turn pick K`) pick a row; Cancel closes it
//! (not the finishing blow's: that one waits for an answer).

use gfx::prelude::*;

use super::{Aim, Who};
use crate::runtime::input::{self, Act};
use crate::runtime::skin;
use crate::runtime::text::{self, draw_plain, measure_plain, Role};
use crate::runtime::Game;

/// What the window chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum MenuKind {
    Cast,
    Class,
    Attack,
    /// A melee hit drops a foe to 0 HP: kill or knock out.
    Finish,
    /// Ready: an attack or a spell, held for a trigger.
    Ready,
    /// A reaction the hero may take now (Shield, Hellish Rebuke…): the fight waits for it.
    Reaction,
    /// The beast to become (Wild Shape, Polymorph on the hero).
    Shape,
    /// The mode of a spell being cast (`SpellPart::Mode`: Enlarge or Reduce, Chromatic Orb's damage type).
    Mode,
    /// Where a travel spell goes (`SpellPart::Travel`: Teleport).
    Place,
}

/// What picking a row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum MenuPick {
    /// A spell at a slot level (0 = a cantrip).
    Cast(String, u32),
    /// A class action by its id.
    Class(String),
    /// Attack with the weapon: strike in melee or throw it.
    Attack { thrown: bool },
    /// A spell from an item (a wand) at a slot level, spending its charges.
    ItemCast { item: String, spell: String, slot: u32 },
    /// The magic of an item that is used while it is worn (`MagicItem::use_worn`).
    WornUse(String),
    /// The held finishing blow kills or knocks out.
    Finish { knock_out: bool },
    /// Ready the attack: when a foe comes within reach.
    ReadyAttack,
    /// Ready a spell at a slot level: when a foe comes within its range.
    ReadySpell(String, u32),
    /// The held attack goes on with this reaction (or none).
    React(super::reactions::ReactChoice),
    /// Take this beast's shape (its character definition).
    Shape(String),
    /// Heroic Inspiration armed by hand (the option *Keep it*): the next failed d20 test of the hero's (of the party
    /// member whose turn it is) is rolled again.
    Inspiration,
    /// Tactical Master's next property for a party member's attacks (the hero's is chosen in the sheet's mastery list).
    Tactical,
    /// A spell at a slot level in its mode `k` (`SpellPart::Mode`).
    Mode(String, u32, usize),
    /// Ready a spell at a slot level in its mode `k`.
    ReadyMode(String, u32, usize),
    /// A class action, a feat's or a species' that casts a spell, in the spell's mode `k` (`SpellPart::Mode`).
    ClassMode(String, usize),
    /// A travel spell's place `k` (`SpellPart::Travel`).
    Place(usize),
}

/// The rows of the Kill / Knock out window.
pub(super) fn finish_rows() -> Vec<MenuRow> {
    vec![
        MenuRow { label: crate::lang::tr_ui("Kill").into_owned(), detail: String::new(), why: None, pick: MenuPick::Finish { knock_out: false } },
        MenuRow { label: crate::lang::tr_ui("Knock out").into_owned(), detail: crate::lang::tr_ui("unconscious, alive").into_owned(), why: None, pick: MenuPick::Finish { knock_out: true } },
    ]
}

#[derive(Clone, Debug)]
pub(in crate::runtime) struct MenuRow {
    pub label: String,
    /// Shown dimmer after the label (dice, range, uses left).
    pub detail: String,
    /// Why it can't be picked now (greyed).
    pub why: Option<&'static str>,
    pub pick: MenuPick,
}

/// An open choice window.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct FightMenu {
    pub kind: MenuKind,
    pub rows: Vec<MenuRow>,
    pub sel: usize,
    /// The first row shown (a long list scrolls).
    pub scroll: usize,
}

const ROW_H: f32 = 24.0;
const FONT: f32 = 18.0;

impl MenuKind {
    fn title(self) -> &'static str {
        match self {
            MenuKind::Cast => "Cast a spell",
            MenuKind::Class => "Class action",
            MenuKind::Attack => "Attack",
            MenuKind::Finish => "The foe falls: kill or knock out?",
            MenuKind::Ready => "Ready",
            MenuKind::Reaction => "Reaction",
            MenuKind::Shape => "Which beast?",
            MenuKind::Mode => "Which way?",
            MenuKind::Place => "Where to?",
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            MenuKind::Cast => "cast",
            MenuKind::Class => "class",
            MenuKind::Attack => "attack",
            MenuKind::Finish => "finish",
            MenuKind::Ready => "ready",
            MenuKind::Reaction => "reaction",
            MenuKind::Shape => "shape",
            MenuKind::Mode => "mode",
            MenuKind::Place => "place",
        }
    }
}

impl Game {
    /// The rows of the Cast window for `who`: every spell and slot level it can cast now, then
    /// the spells it knows or prepared but can't cast now, greyed with the reason.
    pub(in crate::runtime) fn cast_rows(&self, who: Who) -> Vec<MenuRow> {
        let options = self.cast_options(who);
        let mut rows: Vec<MenuRow> = options
            .iter()
            .map(|(id, slot)| {
                let name = self.project.db.spell(id).map_or(id.clone(), |d| crate::lang::tr(&d.name));
                let again = *slot == 0 && self.project.db.spell(id).is_some_and(|d| d.level > 0);
                let slot_text = if again { crate::lang::tr_ui("again").into_owned() } else if *slot == 0 { crate::lang::tr_ui("cantrip").into_owned() } else { format!("{} {slot}", crate::lang::tr_ui("slot")) };
                // (A smite is cast right after a melee hit, when the game asks.)
                let after_hit = !again && self.project.db.spell(id).is_some_and(|d| d.casting == crate::skills::SpellCast::AfterHit);
                MenuRow { label: name, detail: format!("{slot_text}  {}", self.spell_detail(id)), why: after_hit.then_some("Cast it right after a melee hit"), pick: MenuPick::Cast(id.clone(), *slot) }
            })
            .collect();
        let mut others: Vec<String> = self.known_of(who);
        for s in self.prepared_of(who) {
            if !others.contains(&s) {
                others.push(s);
            }
        }
        for id in others.into_iter().filter(|s| !options.iter().any(|o| o.0 == *s)) {
            let Some(d) = self.project.db.spell(&id) else { continue };
            if d.story_only {
                continue;
            }
            rows.push(MenuRow {
                label: crate::lang::tr(&d.name),
                detail: if d.level == 0 { crate::lang::tr_ui("cantrip").into_owned() } else { format!("{} {}", crate::lang::tr_ui_in("level (spell)", "level"), d.level) },
                why: Some(self.cast_refusal(who, &id, "Not prepared")),
                pick: MenuPick::Cast(id.clone(), d.level),
            });
        }
        rows.extend(self.item_cast_rows(who, None));
        rows
    }

    /// The Mode window's rows for spell `id` cast at `slot` (`SpellPart::Mode`): a row a mode, with what it
    /// does; empty when the spell has no modes.
    pub(in crate::runtime) fn mode_rows(&self, id: &str, slot: u32) -> Vec<MenuRow> {
        let Some(d) = self.project.db.spell(id) else { return Vec::new() };
        let who = self.fight.as_ref().map_or(Who::HERO, |c| c.current().who);
        // (Used again: the slot it was cast with.)
        let level = if slot == 0 && d.level > 0 { self.again_slot(who, id).unwrap_or(d.level) } else { slot };
        let holds = |m: &crate::skills::SpellDef| self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| !f.out && self.holds_with(who, m, f.who)));
        d.modes()
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let why = if level < d.mode_from(k) {
                    Some("A higher spell slot is needed")
                } else if self.holds_none(who, &d.in_mode(k)) {
                    Some("It holds nobody")
                } else {
                    d.in_mode(k).for_held().then_some(()).filter(|_| !holds(d)).map(|_| "It holds nobody")
                };
                MenuRow { label: crate::lang::tr(m), detail: self.mode_summary(who, d, k, level), why, pick: MenuPick::Mode(id.to_string(), slot, k) }
            })
            .collect()
    }

    /// Whether spell `d` only keeps hold of what an earlier casting made (`SpellPart::Reassert`), and none of that is here.
    pub(in crate::runtime) fn holds_none(&self, who: Who, d: &crate::skills::SpellDef) -> bool {
        d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Reassert { .. })) && self.summoned_by(&self.spell_source(who, d)) == 0
    }

    /// The Cast window's rows of spells from items (`only`: of that item): "Magic Missile
    /// (Wand of Magic Missiles)  slot 2  2 charges".
    pub(in crate::runtime) fn item_cast_rows(&self, who: Who, only: Option<&str>) -> Vec<MenuRow> {
        self.item_casts(who)
            .into_iter()
            .filter(|(c, _)| only.is_none_or(|o| o == c.item))
            .map(|(c, why)| {
                let spell = self.project.db.spell(&c.spell.spell).map_or(c.spell.spell.clone(), |d| crate::lang::tr(&d.name));
                let item = self.project.db.item(&c.item).map_or(c.item.clone(), |d| crate::lang::tr(&d.name));
                let charges = match c.charges {
                    0 => String::new(),
                    1 => format!("  1 {}", crate::lang::tr_ui("charge")),
                    n => format!("  {n} {}", crate::lang::tr_ui("charges")),
                };
                let slot = if c.slot == 0 { crate::lang::tr_ui("cantrip").into_owned() } else { format!("{} {}", crate::lang::tr_ui("slot"), c.slot) };
                MenuRow { label: format!("{spell} ({item})"), detail: format!("{slot}{charges}"), why, pick: MenuPick::ItemCast { item: c.item.clone(), spell: c.spell.spell.clone(), slot: c.slot } }
            })
            .chain(self.worn_uses(who).into_iter().filter(|u| only.is_none_or(|o| o == u.0)).map(|(id, on, why)| {
                let m = self.project.db.item(&id).and_then(|d| d.magic.clone()).unwrap_or_default();
                let detail = match (on, m.use_charges) {
                    (true, _) => crate::lang::tr_ui(if m.use_ends_free { "on: end it, free" } else { "on: end it, Bonus Action" }).into_owned(),
                    (false, 0) => String::new(),
                    (false, 1) => format!("1 {}", crate::lang::tr_ui("charge")),
                    (false, n) => format!("{n} {}", crate::lang::tr_ui("charges")),
                };
                MenuRow { label: self.project.db.item(&id).map_or(id.clone(), |d| crate::lang::tr(&d.name)), detail, why, pick: MenuPick::WornUse(id) }
            }))
            .collect()
    }

    /// A spell's range and what it rolls, short ("120 ft  2d10").
    fn spell_detail(&self, id: &str) -> String {
        let Some(d) = self.project.db.spell(id) else { return String::new() };
        let who = self.fight.as_ref().map_or(Who::HERO, |c| c.current().who);
        let mut s = crate::lang::tr_ui(&self.spell_range(who, d).label()).into_owned();
        if let Some(a) = d.area {
            s += &format!("  {}", a.label());
        }
        s
    }

    /// The rows of the Class window: every class action, greyed with the reason it can't be
    /// used now.
    pub(super) fn class_rows(&self, who: Who) -> Vec<MenuRow> {
        let mut rows: Vec<MenuRow> = self
            .class_acts(who)
            .into_iter()
            .map(|a| {
                let mut detail = crate::lang::tr_ui(a.cost.label()).into_owned();
                if let Some((left, max)) = (!a.resource.is_empty()).then(|| self.uses(who, &a.resource)).flatten() {
                    detail += &format!("  {left}/{max}");
                }
                // (None left: a use of another resource pays, Intimidating Presence's of Rage.)
                if let Some((id, _)) = self.paid_by(who, &a).filter(|(id, _)| *id == a.instead) {
                    let name = self.class_acts(who).iter().find(|x| x.resource == id).map_or(id.to_string(), |x| crate::lang::tr(&x.name));
                    detail += &self.uses(who, id).map_or(String::new(), |(left, max)| format!("  {name} {left}/{max}"));
                }
                MenuRow { label: crate::lang::tr(&a.name), detail, why: self.class_act_ready(who, &a).err(), pick: MenuPick::Class(a.id.clone()) }
            })
            .collect();
        // (Heroic Inspiration kept by the player's option: spent from here, free, SRD 5.2.1.)
        if self.settings.keep_inspiration && self.holds_inspiration(who) {
            let why = self.inspiration_is_armed(who).then_some("Armed");
            rows.push(MenuRow { label: crate::lang::tr_ui("Heroic Inspiration").into_owned(), detail: crate::lang::tr_ui("Reroll your next failed d20 test").into_owned(), why, pick: MenuPick::Inspiration });
        }
        // (A party member's Tactical Master, 0.44: its own choice, free.)
        if who != Who::HERO && self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::TacticalMaster)) {
            let now = self.tactical_of(who).map_or_else(|| crate::lang::tr_ui("the weapon's own").into_owned(), crate::runtime::mastery::mastery_name);
            rows.push(MenuRow { label: crate::lang::tr_ui("Tactical Master").into_owned(), detail: now, why: None, pick: MenuPick::Tactical });
        }
        rows
    }

    /// The rows of the Attack window when `who` can also throw its weapon: strike or throw.
    /// Empty when there is nothing to choose (the attack is aimed at once).
    pub(super) fn attack_rows(&self, who: Who) -> Vec<MenuRow> {
        let specs = self.attack_specs(who);
        let Some(throw) = specs.iter().find(|s| s.thrown) else { return Vec::new() };
        // (Nothing to choose: a flask is only thrown.)
        if specs.iter().all(|s| s.thrown) {
            return Vec::new();
        }
        let what = self.thrown_item_name(who, throw);
        let mut rows = Vec::new();
        if let Some(s) = specs.iter().find(|s| !s.ranged) {
            rows.push(MenuRow { label: format!("{}: {what}", crate::lang::tr_ui("Strike")), detail: format!("{}  {}", s.dice, crate::lang::feet((s.reach.max(1) * 5) as f32)), why: None, pick: MenuPick::Attack { thrown: false } });
        }
        rows.push(MenuRow { label: format!("{}: {what}", crate::lang::tr_ui("Throw")), detail: format!("{}  {}/{}", throw.dice, crate::lang::feet_number((throw.range * 5) as f32), crate::lang::feet((throw.long * 5) as f32)), why: None, pick: MenuPick::Attack { thrown: true } });
        rows
    }

    /// The rows of the Ready window: the attack (when a foe comes within reach), and each spell
    /// with a creature as its target it can cast now (when a foe comes within its range).
    pub(super) fn ready_rows(&self, who: Who) -> Vec<MenuRow> {
        let mut rows = Vec::new();
        if let Some(s) = self.melee_spec(who) {
            let ft = s.reach.max(1) * 5;
            rows.push(MenuRow { label: crate::lang::tr_ui("Attack").into_owned(), detail: crate::lang::tr_ui(&format!("when a foe comes within {}", crate::lang::feet(ft as f32))).into_owned(), why: None, pick: MenuPick::ReadyAttack });
        }
        for (id, slot) in self.cast_options(who) {
            let Some(d) = self.project.db.spell(&id) else { continue };
            let aimed = d.area.is_none() && d.range != crate::skills::SpellRange::Caster && d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Attack { .. } | crate::skills::SpellPart::Save { .. } | crate::skills::SpellPart::Damage { .. } | crate::skills::SpellPart::Condition { .. }));
            if !aimed || d.casting != crate::skills::SpellCast::Action {
                continue;
            }
            let label = if slot == 0 { crate::lang::tr(&d.name) } else { format!("{} ({} {slot})", crate::lang::tr(&d.name), crate::lang::tr_ui("slot")) };
            let ft = d.range.tiles().max(1) * 5;
            rows.push(MenuRow { label, detail: crate::lang::tr_ui(&format!("when a foe comes within {}", crate::lang::feet(ft as f32))).into_owned(), why: self.cant_ready(who, d, slot), pick: MenuPick::ReadySpell(id.clone(), slot) });
        }
        rows
    }

    /// Ready › Attack: the attack waits for a foe to come within reach (the reaction).
    pub(super) fn ready_attack(&mut self) {
        let Some(c) = &mut self.fight else { return };
        let who = c.current().who;
        c.turn.action = true;
        if let Some(f) = c.fighter_mut(who) {
            f.readied = true;
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("readies an attack")));
    }

    /// Why `who` hasn't what readying spell `d` at `slot` takes: it is cast as it is readied (SRD 5.2.1, *Ready*: "expending any
    /// resources used to cast it"), so one spell slot a turn, its costly component at hand, and where and as it can cast at all: not
    /// silenced, in an antimagic field, raging or in a shape without spells.
    fn cant_ready(&self, who: Who, d: &crate::skills::SpellDef, slot: u32) -> Option<&'static str> {
        let spent = self.fight.as_ref().is_some_and(|c| c.turn.slot_spent);
        if !super::casting::slot_allowed(spent, slot >= 1 && !self.monster_innate(who, &d.id)) {
            Some("One spell slot a turn")
        } else if self.raging(who) {
            Some("No spells while raging")
        } else if self.harmless(who) {
            Some("Not in this shape")
        } else if d.verbal() && self.silenced(who) {
            Some("Silence: no words of magic here")
        } else if self.in_antimagic(who) {
            Some("Antimagic: no magic works here")
        } else if !self.has_costly(who, d) {
            Some("Its costly component is missing")
        } else {
            None
        }
    }

    /// Ready › a spell: its slot (this turn's one) and its costly component are spent now and it is held with concentration until
    /// a foe comes within its range (or the next turn: then it is lost). `mode`: the way chosen for it (`SpellPart::Mode`).
    pub(super) fn ready_spell(&mut self, id: &str, slot: u32, mode: usize) -> Result<(), &'static str> {
        let who = self.fight.as_ref().ok_or("No fight")?.current().who;
        if !self.cast_options(who).iter().any(|(s, l)| s == id && *l == slot) {
            return Err("You can't cast that spell");
        }
        let d = self.project.db.spell(id).cloned().ok_or("No such spell")?;
        if let Some(why) = self.cant_ready(who, &d, slot) {
            return Err(why);
        }
        if slot >= 1 {
            self.spend_slot(who, slot);
            if let Some(c) = &mut self.fight {
                c.turn.slot_spent = true;
            }
        }
        self.use_costly(who, &d);
        if let Some(c) = &mut self.fight {
            c.turn.action = true;
            if let Some(f) = c.fighter_mut(who).filter(|_| d.verbal()) {
                f.hidden = false;
            }
        }
        // (Cast as any other: over with its Invisibility and Sanctuary; Slow may spoil the gestures, and what it cost is spent.)
        self.acted_openly(who);
        let fails = d.somatic() && self.gestures_fail(who);
        let name = self.who_name(who);
        let spell = format!("{}{}", crate::lang::tr(&d.name), d.modes().get(mode).map_or(String::new(), |m| format!(" [{}]", crate::lang::tr(m))));
        self.fight_log(format!("{name}: {} {spell}", crate::lang::tr_ui("readies")));
        // (It is cast now, so a foe that sees it may counter it now: then nothing is held, the action is gone and its slot is back. Only
        // the player's side readies spells, so nobody is ever asked here.)
        if !fails && !self.counter_spell(who, &d, slot, &[], self.who_tile(who)) {
            // (Holding it takes concentration: one it had ends.)
            self.begin_concentration(who, &format!("ready:{id}"), 60.0);
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
                f.readied_spell = Some((id.to_string(), slot, mode));
            }
        }
        Ok(())
    }

    /// The player is choosing a target or a tile for an attack, a spell or a class action (not just
    /// walking): Esc cancels that and doesn't open the pause menu.
    pub(in crate::runtime) fn fight_aiming(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| !c.current().ai && !matches!(c.aim, super::Aim::Move))
    }

    /// Whether a fight's choice window is open (Esc closes it instead of pausing).
    pub(in crate::runtime) fn fight_menu_open(&self) -> bool {
        self.fight.as_ref().is_some_and(|c| c.menu.is_some())
    }

    /// Opens the choice window (the first row that can be picked is selected). False when it
    /// has no rows.
    pub(in crate::runtime) fn open_fight_menu(&mut self, kind: MenuKind, rows: Vec<MenuRow>) -> bool {
        if rows.is_empty() {
            return false;
        }
        let sel = rows.iter().position(|r| r.why.is_none()).unwrap_or(0);
        if let Some(c) = &mut self.fight {
            c.menu = Some(FightMenu { kind, rows, sel, scroll: 0 });
        }
        true
    }

    /// Picks row `k` of the open window: aims the spell or class action, or the attack with the
    /// chosen way (strike / throw). A greyed row says why and keeps the window open.
    pub(super) fn pick_fight_menu_row(&mut self, k: usize) -> Result<(), &'static str> {
        let row = self.fight.as_ref().and_then(|c| c.menu.as_ref()).and_then(|m| m.rows.get(k)).cloned().ok_or("No such row")?;
        if let Some(why) = row.why {
            if let Some(m) = self.fight.as_mut().and_then(|c| c.menu.as_mut()) {
                m.sel = k;
            }
            return Err(why);
        }
        if let Some(c) = &mut self.fight {
            c.menu = None;
        }
        match row.pick {
            // (A spell with modes: which one first, then it is aimed.)
            MenuPick::Cast(id, slot) => {
                if let Some(c) = &mut self.fight {
                    (c.item_cast, c.scroll) = (None, None);
                }
                self.ask_mode(&id, slot);
            }
            MenuPick::Mode(id, slot, k) => {
                self.resolving.mode = k;
                self.aim_spell(&id, slot);
            }
            MenuPick::Class(id) => {
                // (One that casts a spell with modes: which one first, as from the Cast window.)
                let who = self.acting();
                let spell = self.class_acts(who).into_iter().find(|a| a.id == id).and_then(|a| if let crate::classes::ActEffect::Spell { spell, level, .. } = a.effect { Some((spell, level)) } else { None });
                let mut rows = spell.map_or(Vec::new(), |(s, level)| self.mode_rows(&s, level));
                self.resolving.mode = 0;
                if !rows.is_empty() {
                    for (k, r) in rows.iter_mut().enumerate() {
                        r.pick = MenuPick::ClassMode(id.clone(), k);
                    }
                    self.open_fight_menu(MenuKind::Mode, rows);
                    return Ok(());
                }
                self.set_aim(Aim::Feature(id))
            }
            MenuPick::ClassMode(id, k) => {
                self.resolving.mode = k;
                self.set_aim(Aim::Feature(id));
            }
            MenuPick::Attack { thrown } => {
                self.set_aim(Aim::Attack);
                if let Some(c) = &mut self.fight {
                    c.attack_mode = Some(thrown);
                }
            }
            MenuPick::ItemCast { item, spell, slot } => {
                let who = self.fight.as_ref().map_or(Who::HERO, |c| c.current().who);
                let cast = self.item_casts(who).into_iter().map(|c| c.0).find(|c| c.item == item && c.spell.spell == spell && c.slot == slot).ok_or("No charges left")?;
                if let Some(c) = &mut self.fight {
                    (c.item_cast, c.scroll) = (Some(cast), None);
                }
                self.ask_mode(&spell, slot);
            }
            MenuPick::WornUse(item) => self.use_worn(self.acting(), &item)?,
            MenuPick::Finish { knock_out } => self.finish_blow(knock_out),
            MenuPick::ReadyAttack => self.ready_attack(),
            // (The way it goes off in is chosen now.)
            MenuPick::ReadySpell(id, slot) => {
                let mut rows = self.mode_rows(&id, slot);
                rows.iter_mut().for_each(|r| {
                    if let MenuPick::Mode(id, slot, k) = r.pick.clone() {
                        r.pick = MenuPick::ReadyMode(id, slot, k);
                    }
                });
                if !self.open_fight_menu(MenuKind::Mode, rows) {
                    self.ready_spell(&id, slot, 0)?;
                }
            }
            MenuPick::ReadyMode(id, slot, k) => self.ready_spell(&id, slot, k)?,
            MenuPick::React(r) => self.resume_reaction(r),
            MenuPick::Shape(form) => self.pick_shape(&form),
            MenuPick::Place(k) => self.pick_spell_place(k),
            MenuPick::Inspiration => self.arm_inspiration(self.acting())?,
            // (The next property; the window stays open on the row.)
            MenuPick::Tactical => {
                let who = self.acting();
                self.set_tactical(who, Self::next_tactical(self.tactical_of(who)));
                let rows = self.class_rows(who);
                let k = rows.iter().position(|r| r.pick == MenuPick::Tactical).unwrap_or(0);
                self.open_fight_menu(MenuKind::Class, rows);
                if let Some(m) = self.fight.as_mut().and_then(|c| c.menu.as_mut()) {
                    m.sel = k;
                }
            }
        }
        Ok(())
    }

    /// Spell `id` at `slot` was chosen (from a slot, an item, a scroll): which of its ways first when it has some (`SpellPart::Mode`),
    /// then it is aimed.
    pub(in crate::runtime) fn ask_mode(&mut self, id: &str, slot: u32) {
        // (Hex over to another creature: in the way it was cast in.)
        let kept = slot == 0 && self.again_mode(self.acting(), id).is_some();
        let rows = if kept { Vec::new() } else { self.mode_rows(id, slot) };
        self.resolving.mode = 0;
        if !self.open_fight_menu(MenuKind::Mode, rows) {
            self.aim_spell(id, slot);
        }
    }

    /// The window's input (it takes all of the turn's input while open). True while open.
    pub(super) fn fight_menu_input(&mut self) -> bool {
        let Some(menu) = self.fight.as_ref().and_then(|c| c.menu.clone()) else { return false };
        let n = menu.rows.len();
        let mut sel = menu.sel;
        if input::act_pressed(Act::Up) {
            sel = (sel + n - 1) % n;
        }
        if input::act_pressed(Act::Down) {
            sel = (sel + 1) % n;
        }
        // A long list scrolls: the wheel moves it, and the selection stays in view.
        let shown = self.fight_menu_shown(&menu);
        let mut scroll = menu.scroll.min(n.saturating_sub(shown));
        crate::runtime::ui::wheel_list(&mut sel, &mut scroll, n, shown, input::wheel());
        let (_, rects) = self.fight_menu_layout(&FightMenu { scroll, ..menu.clone() });
        let mouse = input::mouse_pos();
        let hovered = rects.iter().position(|r| r.contains(mouse)).map(|k| k + scroll.min(n.saturating_sub(shown)));
        let moved = self.fight.as_ref().is_some_and(|c| c.mouse_last != mouse);
        if let (Some(h), true) = (hovered, input::mouse_pressed(MouseButton::Left) || moved) {
            sel = h;
        }
        if sel != menu.sel {
            scroll = scroll.min(sel).max((sel + 1).saturating_sub(shown));
        }
        scroll = scroll.min(n.saturating_sub(shown));
        if let Some(c) = &mut self.fight {
            c.mouse_last = mouse;
            if let Some(m) = &mut c.menu {
                m.sel = sel;
                m.scroll = scroll;
            }
        }
        let pick = input::act_pressed(Act::Confirm) || input::act_pressed(Act::Attack) || (input::mouse_pressed(MouseButton::Left) && hovered.is_some());
        if pick {
            if let Err(why) = self.pick_fight_menu_row(sel) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
        } else if menu.kind != MenuKind::Finish && (input::act_pressed(Act::Cancel) || input::mouse_pressed(MouseButton::Right) || (input::mouse_pressed(MouseButton::Left) && hovered.is_none())) {
            if let Some(c) = &mut self.fight {
                c.menu = None;
            }
            // (Closing the Reaction window = no reaction.)
            if menu.kind == MenuKind::Reaction {
                self.resume_reaction(super::reactions::ReactChoice::Pass);
            }
            if menu.kind == MenuKind::Shape {
                self.leave_shape_pick();
            }
            if menu.kind == MenuKind::Place {
                self.windows.spell_places = None;
            }
        }
        true
    }

    /// The bottom of the window: above the action bar.
    fn fight_menu_bottom(&self) -> f32 {
        self.bar_layout().first().map_or(screen_height() - 40.0, |r| r.y) - 34.0
    }

    /// The window's head (its title) and the room under the rows (the frame).
    fn fight_menu_frame() -> (f32, f32) {
        let inset = skin::inset();
        ((inset + 22.0).max(34.0), (inset + 2.0).max(10.0))
    }

    /// How many rows the window shows at once (from 60 px under the top of the screen down to
    /// the action bar; more scroll).
    fn fight_menu_shown(&self, menu: &FightMenu) -> usize {
        let (head, foot) = Self::fight_menu_frame();
        let room = self.fight_menu_bottom() - 60.0 - head - foot;
        ((room / ROW_H).floor().max(3.0) as usize).min(menu.rows.len())
    }

    /// The window's panel and the rects of the rows shown (from `menu.scroll`; above the action
    /// bar, centred).
    fn fight_menu_layout(&self, menu: &FightMenu) -> (Rect, Vec<Rect>) {
        let _font = text::role(Role::Hud);
        let (head, foot) = Self::fight_menu_frame();
        let inset = skin::inset().max(8.0);
        let width = menu.rows.iter().map(|r| measure_plain(&format!("{}    {}", r.label, row_tail(r)), FONT).width).fold(measure_plain(&self.fight_menu_title(menu.kind), FONT).width + 90.0, f32::max) + 2.0 * inset + 24.0;
        let w = width.min(screen_width() - 32.0);
        let shown = self.fight_menu_shown(menu);
        let h = head + shown as f32 * ROW_H + foot;
        let panel = Rect::new((screen_width() - w) / 2.0, (self.fight_menu_bottom() - h).max(60.0), w, h);
        let rows = (0..shown).map(|k| Rect::new(panel.x + inset, panel.y + head + k as f32 * ROW_H, panel.w - 2.0 * inset, ROW_H)).collect();
        (panel, rows)
    }

    /// Where row `k` of the open choice window is on the screen (its middle; for tests). None when no window is
    /// open or the row is scrolled out of it.
    pub fn fight_menu_row_pos(&self, k: usize) -> Option<Vec2> {
        let _in = self.put_in_place();
        let menu = self.fight.as_ref()?.menu.as_ref()?;
        let (_, rects) = self.fight_menu_layout(menu);
        let first = menu.scroll.min(menu.rows.len().saturating_sub(rects.len()));
        rects.get(k.checked_sub(first)?).map(|r| r.center())
    }

    /// The open choice window's title and what each of its rows says after its name (for tests).
    pub fn fight_menu_text(&self) -> Option<(String, Vec<String>)> {
        let _in = self.put_in_place();
        let menu = self.fight.as_ref()?.menu.as_ref()?;
        Some((self.fight_menu_title(menu.kind), menu.rows.iter().map(|r| r.detail.clone()).collect()))
    }

    /// The window's title: the Reaction window's names the party member asked (0.44).
    fn fight_menu_title(&self, kind: MenuKind) -> String {
        match kind {
            MenuKind::Reaction => self.reaction_title(),
            MenuKind::Mode => {
                let spell = self.fight.as_ref().and_then(|c| c.menu.as_ref()).and_then(|m| m.rows.first()).and_then(|r| match &r.pick {
                    MenuPick::Mode(id, ..) | MenuPick::ReadyMode(id, ..) => self.project.db.spell(id),
                    _ => None,
                });
                // (Which spell it is, and what is asked.)
                spell.map_or_else(|| crate::lang::tr_ui(kind.title()).into_owned(), |d| format!("{}: {}", crate::lang::tr(&d.name), crate::lang::tr_ui(d.mode_question())))
            }
            _ => crate::lang::tr_ui(kind.title()).into_owned(),
        }
    }

    /// Draws the open window (in the HUD).
    pub(super) fn draw_fight_menu(&self) {
        let Some(menu) = self.fight.as_ref().and_then(|c| c.menu.as_ref()) else { return };
        let _font = text::role(Role::Hud);
        let (panel, rects) = self.fight_menu_layout(menu);
        skin::panel(panel.x, panel.y, panel.w, panel.h);
        let (head, _) = Self::fight_menu_frame();
        let x = panel.x + skin::inset().max(14.0);
        draw_plain(&self.fight_menu_title(menu.kind), x, panel.y + head - 10.0, FONT, skin::highlight());
        // A list longer than the window: which rows show (it scrolls).
        let scroll = menu.scroll.min(menu.rows.len().saturating_sub(rects.len()));
        if rects.len() < menu.rows.len() {
            let t = crate::lang::tr_ui("{}-{} of {}").replacen("{}", &(scroll + 1).to_string(), 1).replacen("{}", &(scroll + rects.len()).to_string(), 1).replacen("{}", &menu.rows.len().to_string(), 1);
            let tw = measure_plain(&t, FONT - 4.0).width;
            draw_plain(&t, panel.right() - skin::inset().max(14.0) - tw, panel.y + head - 10.0, FONT - 4.0, skin::disabled());
        }
        for ((k, row), r) in menu.rows.iter().enumerate().skip(scroll).zip(&rects) {
            if k == menu.sel {
                skin::cursor(*r, Color::new(1.0, 0.86, 0.45, 1.0));
            }
            let color = if row.why.is_some() { skin::disabled() } else { skin::normal() };
            let tail = row_tail(row);
            let tw = measure_plain(&tail, FONT - 2.0).width;
            // (A label cut short rather than under its detail on a narrow screen.)
            draw_plain(&text::fit_plain(&row.label, FONT, r.w - tw - 28.0), r.x + 8.0, r.y + 17.0, FONT, color);
            draw_plain(&tail, r.right() - tw - 8.0, r.y + 17.0, FONT - 2.0, if row.why.is_some() { skin::disabled() } else { skin::dim() });
        }
    }

    /// `turn menu`: the open window's rows (`>` = selected, `!why` = greyed).
    pub(super) fn fight_menu_status(&self) -> String {
        let Some(menu) = self.fight.as_ref().and_then(|c| c.menu.as_ref()) else { return "no menu".into() };
        let rows: Vec<String> = menu
            .rows
            .iter()
            .enumerate()
            .map(|(k, r)| format!("{}{k}:{}{}", if k == menu.sel { ">" } else { "" }, r.label, r.why.map_or(String::new(), |w| format!("!{w}"))))
            .collect();
        format!("{}[{}]", menu.kind.id(), rows.join(" | "))
    }
}

/// A row's right-hand text: its detail, or why it can't be picked.
fn row_tail(r: &MenuRow) -> String {
    match r.why {
        Some(w) => crate::lang::tr_ui(w).into_owned(),
        None => r.detail.clone(),
    }
}
