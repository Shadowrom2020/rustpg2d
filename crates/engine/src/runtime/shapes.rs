//! Shapes and summons (the SRD's Wild Shape, *Polymorph*, *Find Familiar*, *Conjure Animals*).
//!
//! **Shapes.** The hero in a beast's shape (`CharacterState::shape`) plays with the beast's stat block:
//! its AC, speeds, size, attacks and senses, its STR, DEX and CON (Polymorph: all six scores); no
//! spells. In Wild Shape (SRD 5.2.1) the hero keeps their own hit points and gains temporary ones
//! equal to the druid level; so it is with Polymorph, whose temporary hit points are the beast's hit points: they are gone
//! with the shape, and the shape ends when they are (the rest of the damage goes on to the own hit points). Wild Shape is a class action (`ActEffect::Shape`), *Polymorph* a spell part
//! (`SpellPart::Shape`); the hero chooses among the beasts they know (defeated ones and those on
//! this map) in a window. A character in a shape is a new runtime entity of the beast that keeps
//! the old one (`RtEntity::shape`) until it ends. Shapes end with their time, the spell's
//! concentration, 0 hit points, or (the hero's Wild Shape) using it again as a bonus action. A party member's Wild
//! Shape (0.44) is the hero's way, not a new entity: it stays the same party member (its turns, row, bag, gear and
//! leadership), its shape saved with it (`CharacterState::shape`), its fights played with the beast's stat block
//! ([`Game::member_form_block`]) and drawn as the beast; it ends with its time, at 0 hit points, by using Wild Shape
//! again, and before it leaves the party.
//!
//! **Change shape** (`Action::ChangeShape`, `change_shape()`): a character takes any character
//! definition's shape until it is changed back (a lycanthrope's animal at night and in fights).
//! With *keeps its hit points* the shapes share them (the SRD's shapechangers): dropping to 0 in
//! the shape, it dies in its own.
//!
//! **Summons.** `SpellPart::Summon` puts creatures of a character definition next to the caster
//! (`RtEntity::summon`), on its side: the party's are companions the AI plays (the orders menu
//! works), joining a fight at once. They go with the spell's time or concentration, at 0 hit
//! points, and when the map is left (they aren't saved).

use gfx::prelude::*;

use super::turns::{Fighter, Side};
use super::who::Who;
use super::{Game, RtEntity};
use crate::entity::EntityKind;
use crate::grid::{feet_spot, feet_tile};
use crate::lang::tr_ui;
use crate::path::TilePos;
use crate::srd::StatBlock;
use crate::state::HeroShape;

/// A character in another shape: the one it was, back when the shape ends.
pub(super) struct NpcShape {
    pub orig: RtEntity,
    pub source: String,
    /// Seconds left (0 = until it ends otherwise).
    pub left: f32,
    /// Its hit points go with it ([`Game::change_shape`], a spell's shape); else the old ones come back.
    pub keep_hp: bool,
    /// The temporary hit points a spell's shape lives on (Polymorph): it ends when none are left.
    pub temp: Option<i32>,
}

impl NpcShape {
    /// The spell that gave it (Dispel Magic).
    pub fn orig_source(&self) -> String {
        self.source.clone()
    }
}

/// A summoned creature: what summoned it (a spell's source) and its time.
#[derive(Clone, Debug)]
pub(super) struct Summoned {
    pub source: String,
    /// Seconds left (0 = until it drops to 0 HP or the map is left).
    pub left: f32,
    /// Its stat block as the spell summoned it, when its numbers grow with the slot (`SummonScale`): fights use
    /// this one instead of its definition's.
    pub block: Option<Box<StatBlock>>,
}

/// A shape waiting for the hero's choice of beast (the window's rows).
#[derive(Clone, Debug)]
pub(super) struct ShapePick {
    /// Who takes the shape: the hero, a party member by its Wild Shape on its turn (0.44), or whom a spell was cast on
    /// (Polymorph, `act` None).
    pub who: Who,
    /// The class action it uses (Wild Shape: its resource and cost are spent on the choice).
    pub act: Option<String>,
    pub source: String,
    pub seconds: f32,
    /// The hero keeps INT, WIS and CHA (Wild Shape; Polymorph replaces all six).
    pub keep_mind: bool,
    /// Temporary hit points the shape gives, the hero keeping their own hit points (Wild Shape: the
    /// class level); `None` = as many as the beast has hit points, the shape ending with them (Polymorph).
    pub temp_hp: Option<i32>,
    pub forms: Vec<String>,
    /// The list's title outside fights (the class action's or the spell's name).
    pub title: String,
}

/// What a spell lets somebody become (`SpellPart::Shape`): its highest challenge rating and its creature types (none = a beast; `not` =
/// any but those: with none, any creature).
#[derive(Clone, Copy, Default)]
pub(super) struct Forms<'a> {
    pub max_cr: &'a str,
    pub types: &'a [String],
    pub not: bool,
}

impl Forms<'_> {
    fn takes(&self, creature_type: &str) -> bool {
        let t = creature_type.to_ascii_lowercase();
        if self.types.is_empty() { self.not || t.contains("beast") } else { self.types.iter().any(|x| t.contains(&x.to_ascii_lowercase())) != self.not }
    }
}

/// Seconds a game hour of a shape lasts (as a spell's: 600 rounds of 6 s).
const HOUR: f32 = 3600.0;

/// The source of shapes from *Change shape* (no spell: nothing ends them but changing back).
pub(super) const CHANGED: &str = "change-shape";

impl Game {
    // ------------------------------------------------------------------ the beasts

    /// A character definition's stat block when it is of a creature type among `forms`.
    fn form_block(&self, id: &str, forms: Forms) -> Option<&StatBlock> {
        self.project.db.character(id).and_then(|c| c.stats.as_ref()).filter(|b| forms.takes(&b.creature_type))
    }

    /// The beasts the hero knows (defeated ones, the bestiary's, and those on this map) of a
    /// challenge rating up to `max_cr`, flying (`fly`) and swimming (`swim`) ones only when
    /// allowed: strongest first.
    pub(super) fn known_beasts(&self, max_cr: f32, fly: bool, swim: bool) -> Vec<String> {
        self.known_forms(Forms::default(), max_cr, fly, swim)
    }

    /// [`Self::known_beasts`] among the creatures of `forms`' types.
    fn known_forms(&self, forms: Forms, max_cr: f32, fly: bool, swim: bool) -> Vec<String> {
        let mut ids: Vec<String> = self.world.story.bestiary.keys().cloned().collect();
        ids.extend(self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Character && e.summon.is_none()).map(|e| e.def.clone()));
        ids.sort();
        ids.dedup();
        self.fitting_beasts(ids, forms, max_cr, fly, swim)
    }

    /// Of `ids`, the beasts (or `forms`' types) within the limits: strongest first, then by name.
    fn fitting_beasts(&self, ids: Vec<String>, forms: Forms, max_cr: f32, fly: bool, swim: bool) -> Vec<String> {
        let mut out: Vec<(f32, String, String)> = ids
            .into_iter()
            .filter_map(|id| {
                let b = self.form_block(&id, forms)?;
                let cr = crate::srd::encounter::parse_cr(&b.cr)?;
                (cr <= max_cr + 0.001 && (fly || b.speeds.fly == 0) && (swim || b.speeds.swim == 0)).then(|| (cr, self.project.db.character(&id).map_or(id.clone(), |c| c.name.clone()), id))
            })
            .collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        out.into_iter().map(|x| x.2).collect()
    }

    /// The project's beasts up to `max_cr` (a foe polymorphed becomes the weakest).
    fn all_beasts(&self, forms: Forms, max_cr: f32) -> Vec<String> {
        let ids = self.project.db.characters.iter().map(|c| c.id.clone()).collect();
        self.fitting_beasts(ids, forms, max_cr, true, true)
    }

    /// A creature's challenge rating, or the hero's (and a party member's) level.
    fn level_or_cr(&self, who: Who) -> f32 {
        match who.npc() {
            None => self.world.player_level() as f32,
            Some(uid) => match self.member_class(uid) {
                Some((_, level)) => level as f32,
                None => self.who_block(who).and_then(|b| crate::srd::encounter::parse_cr(&b.cr)).unwrap_or(0.0),
            },
        }
    }

    // ------------------------------------------------------------------ the hero

    /// The hero's shape's stat block (with the hero's ability scores of now: the beast's STR, DEX
    /// and CON were taken over).
    pub(super) fn hero_form_block(&self) -> Option<StatBlock> {
        let s = self.world.hero.shape.as_ref()?;
        let mut b = self.project.db.character(&s.form).and_then(|c| c.stats.clone())?;
        b.abilities = self.world.person.abilities;
        Some(b)
    }

    /// The hero takes beast `form`'s shape, keeping their own hit points: with `temp_hp` gaining that many temporary ones
    /// (Wild Shape), else as many as the beast has hit points, the shape ending when they are gone (Polymorph).
    pub(super) fn shape_hero(&mut self, form: &str, source: &str, seconds: f32, keep_mind: bool, temp_hp: Option<i32>) {
        let Some(b) = self.project.db.character(form).and_then(|c| c.stats.clone()) else { return };
        if self.world.hero.shape.is_some() {
            self.revert_hero();
        }
        let own = self.world.person.abilities;
        let mut scores = b.abilities;
        if keep_mind {
            for k in 3..6 {
                scores.0[k] = own.0[k];
            }
        }
        self.world.person.abilities = scores;
        self.world.hero.shape = Some(HeroShape { form: form.to_string(), source: source.to_string(), abilities: own, seconds, on_temp_hp: temp_hp.is_none() });
        self.gain_temp_hp(Who::HERO, temp_hp.unwrap_or(b.hp.max(1)));
        // (No spells in a beast's shape; concentration on one goes on.)
        self.cancel_aim();
        let name = self.who_name(Who::HERO);
        let beast = self.project.db.character(form).map_or(form.to_string(), |c| crate::lang::tr(&c.name));
        self.shape_note(format!("{name} {} {beast}", tr_ui("takes the shape of")));
        self.shape_puff(self.player().pos);
    }

    /// The hero's own shape is back, with its scores; the hit points stay as they are, a spell's temporary ones go.
    pub(super) fn revert_hero(&mut self) {
        let Some(s) = self.world.hero.shape.take() else { return };
        self.world.person.abilities = s.abilities;
        self.world.hero.hp = Some(self.hp().clamp(0, self.player_max_hp()));
        if s.on_temp_hp {
            self.world.hero.temp_hp = 0;
        }
        let name = self.who_name(Who::HERO);
        self.shape_note(format!("{name} {}", tr_ui("is back in their own shape")));
        self.shape_puff(self.player().pos);
    }

    /// The hero drops to 0 hit points in a beast's shape: it is themselves who fall, a spell that gave the shape is over.
    pub(super) fn hero_falls_as_self(&mut self) {
        let Some(source) = self.world.hero.shape.as_ref().map(|s| s.source.clone()) else { return };
        self.revert_hero();
        self.spell_over(&source);
    }

    /// Whether `who` is in a shape that lives on its temporary hit points (Polymorph, SRD 5.2.1).
    pub(super) fn in_spell_shape(&self, who: Who) -> bool {
        match who {
            Who::HERO => self.world.hero.shape.as_ref().is_some_and(|s| s.on_temp_hp),
            w => self.loaded.entities.who(w).and_then(|e| e.shape.as_ref()).is_some_and(|s| s.temp.is_some()),
        }
    }

    /// The temporary hit points of `who`'s spell's shape are gone: it is itself again and the spell is over (SRD 5.2.1,
    /// *Polymorph*).
    pub(super) fn end_spell_shape(&mut self, who: Who) {
        if !self.in_spell_shape(who) {
            return;
        }
        if who.is_hero() {
            self.hero_falls_as_self();
        } else if let Some(i) = self.who_index(who) {
            let source = self.loaded.entities[i].shape.as_ref().map(|s| s.source.clone()).unwrap_or_default();
            self.revert_npc(i, 0);
            self.spell_over(&source);
        }
    }

    /// A spell's shape is over before its time: its caster's concentration on it ends too.
    pub(super) fn spell_over(&mut self, source: &str) {
        let Some((_, by)) = source.split_once('@') else { return };
        let who = if by == "player" { Who::HERO } else { match by.parse() { Ok(uid) => Who::of(uid), Err(_) => return } };
        if self.concentration_of(who).as_deref() == Some(source) {
            self.end_concentration(who);
        }
    }

    // ------------------------------------------------------------------ party members

    /// The beast's shape party member `who` is in (its Wild Shape, 0.44; saved with it in `CharacterState::shape`).
    pub(super) fn member_shape(&self, who: Who) -> Option<&HeroShape> {
        let uid = who.npc()?;
        let k = self.member_save_index(uid)?;
        self.world.party.members[k].sheet.shape.as_ref()
    }

    /// Whether `who` is in a beast's shape it took itself or was given: the hero's, a party member's Wild Shape.
    pub(super) fn in_own_shape(&self, who: Who) -> bool {
        match who {
            Who::HERO => self.world.hero.shape.is_some(),
            w => self.member_shape(w).is_some(),
        }
    }

    /// A party member's shape's stat block, as the hero's ([`Self::hero_form_block`]): the beast's, with the member's
    /// own INT, WIS and CHA (SRD 5.2.1, *Wild Shape*). None when it isn't in one.
    pub(super) fn member_form_block(&self, who: Who) -> Option<StatBlock> {
        let s = self.member_shape(who)?;
        let mut b = self.project.db.character(&s.form).and_then(|c| c.stats.clone())?;
        let uid = who.npc()?;
        if let Some(own) = self.member_block(uid) {
            for k in 3..6 {
                b.abilities.0[k] = own.abilities.0[k];
            }
        }
        Some(b)
    }

    /// Puts beast `form`'s model on a party member's entity (its own kept in its link for the shape's end).
    pub(super) fn wear_beast_look(&self, rt: &mut RtEntity, form: &str) {
        if let Some(d) = self.project.db.character(form) {
            put_on_look(rt, d.appearance.clone());
        }
    }

    /// Party member `uid` takes beast `form`'s shape by its Wild Shape (0.44): the same entity and party member (its
    /// place in the turns, its bag, gear and party row), played with the beast's stat block, its own hit points kept
    /// and `temp_hp` temporary ones gained (SRD 5.2.1), for `seconds`.
    pub(super) fn shape_member(&mut self, uid: u32, form: &str, source: &str, seconds: f32, temp_hp: i32) {
        if self.project.db.character(form).is_none_or(|c| c.stats.is_none()) {
            return;
        }
        let who = Who::of(uid);
        if self.member_shape(who).is_some() {
            self.revert_member(uid);
        }
        let (Some(k), Some(i)) = (self.member_save_index(uid), self.who_index(who)) else { return };
        self.world.party.members[k].sheet.shape = Some(HeroShape { form: form.to_string(), source: source.to_string(), abilities: Default::default(), seconds, on_temp_hp: false });
        if let Some(look) = self.project.db.character(form).map(|d| d.appearance.clone()) {
            put_on_look(&mut self.loaded.entities[i], look);
        }
        self.gain_temp_hp(who, temp_hp);
        self.cancel_aim();
        let name = self.who_name(who);
        let beast = self.project.db.character(form).map_or(form.to_string(), |c| crate::lang::tr(&c.name));
        self.shape_note(format!("{name} {} {beast}", tr_ui("takes the shape of")));
        self.shape_puff(self.loaded.entities[i].body.pos);
    }

    /// Party member `uid` is itself again (its Wild Shape over): its own model; its hit points stay as they are.
    pub(super) fn revert_member(&mut self, uid: u32) {
        let who = Who::of(uid);
        let Some(k) = self.member_save_index(uid) else { return };
        if self.world.party.members[k].sheet.shape.take().is_none() {
            return;
        }
        let Some(i) = self.who_index(who) else { return };
        let e = &mut self.loaded.entities[i];
        if let Some(own) = e.companion.as_mut().and_then(|l| l.own_look.take()) {
            e.person.appearance = *own;
        }
        let pos = e.body.pos;
        let name = self.who_name(who);
        self.shape_note(format!("{name} {}", tr_ui("is back in its own shape")));
        self.shape_puff(pos);
    }

    // ------------------------------------------------------------------ characters

    /// Character `i` takes beast `form`'s shape (a new entity of the beast, keeping the old one).
    pub(super) fn shape_npc(&mut self, i: usize, form: &str, source: &str, seconds: f32) {
        if self.project.db.character(form).is_none() {
            return;
        }
        let (uid, pos, facing) = {
            let e = &self.loaded.entities[i];
            (e.uid, e.body.pos, e.body.facing)
        };
        let mut new = self.new_rt_entity(EntityKind::Character, form, uid, "", pos, facing, true);
        let old = &mut self.loaded.entities[i];
        // (It stays who it is: its side, its party link, its conditions.)
        new.hostile = old.hostile;
        new.faction = old.faction;
        new.person.faction_placed = old.person.faction_placed.clone();
        new.person.faction_set = old.person.faction_set.clone();
        new.companion = old.companion.take();
        new.person.own_effects = std::mem::take(&mut old.person.own_effects);
        new.home = old.home;
        new.name = old.name.clone();
        new.spawned_by = old.spawned_by;
        new.summon = old.summon.clone();
        let name = self.display_name(i);
        let orig = std::mem::replace(&mut self.loaded.entities[i], new);
        self.loaded.entities[i].shape = Some(Box::new(NpcShape { orig, source: source.to_string(), left: seconds, keep_hp: false, temp: None }));
        self.occupy(i);
        let beast = self.project.db.character(form).map_or(form.to_string(), |c| crate::lang::tr(&c.name));
        self.shape_note(format!("{name} {} {beast}", tr_ui("takes the shape of")));
        self.shape_puff(pos);
    }

    /// Character `i` is itself again, `over` damage carried over (at 0 HP it falls or dies).
    pub(super) fn revert_npc(&mut self, i: usize, over: i32) {
        let Some(s) = self.loaded.entities[i].shape.take() else { return };
        let mut orig = s.orig;
        let cur = &mut self.loaded.entities[i];
        orig.body.pos = cur.body.pos;
        orig.body.facing = cur.body.facing;
        orig.hostile = cur.hostile;
        orig.faction = cur.faction;
        orig.person.faction_set = cur.person.faction_set.clone();
        orig.companion = cur.companion.take();
        orig.person.own_effects = std::mem::take(&mut cur.person.own_effects);
        let (now, pos) = (cur.own_hp, orig.body.pos);
        self.loaded.entities[i] = orig;
        // (Life drained while it was the beast.)
        self.count_max_hp_lost(self.loaded.entities[i].who());
        // (The hit points it kept, or its own of before: a party member's are its sheet's, others' stand on the entity.)
        let member = self.member_of_uid(self.loaded.entities[i].uid).is_some();
        if s.keep_hp && !member {
            self.set_hp_at(i, now.clamp(0, self.loaded.entities[i].max_hp.max(1)));
        } else if !s.keep_hp {
            self.set_hp_at(i, (self.hp_of(&self.loaded.entities[i]) - over.max(0)).max(0));
        }
        if member {
            // (It may have gained a level meanwhile.)
            self.count_member_hp(self.loaded.entities[i].uid);
        }
        self.occupy(i);
        let name = self.display_name(i);
        self.shape_note(format!("{name} {}", tr_ui("is back in its own shape")));
        self.shape_puff(pos);
    }

    /// Damage `n` that took character `i`, with `before` hit points, to 0 in a beast's shape (in a fight and outside one): it is
    /// itself again, the rest of the damage taken by its own hit points; one that took its hit points into the shape
    /// (*Change shape*, Polymorph) is itself on 0. Returns (the HP before, the damage left), unchanged when it is in none or
    /// still stands.
    pub(super) fn npc_shape_takes(&mut self, i: usize, before: i32, n: i32) -> (i32, i32) {
        let e = &self.loaded.entities[i];
        let Some(s) = e.shape.as_ref().filter(|_| self.hp_of(e) <= 0) else { return (before, n) };
        let (source, keeps) = (s.source.clone(), s.keep_hp);
        let own = self.sheet(e.who()).and_then(|m| m.hp).unwrap_or(s.orig.own_hp).min(s.orig.max_hp);
        let over = n - before;
        self.revert_npc(i, if keeps { 0 } else { over });
        self.spell_over(&source);
        if keeps {
            (before, n)
        } else {
            (own, over)
        }
    }

    /// *Change shape*: character `i` takes the shape of character definition `form`, or its own
    /// again (`form` empty or its own definition); `keep_hp` = its hit points go with it.
    pub(super) fn change_shape(&mut self, i: usize, form: &str, keep_hp: bool) {
        let e = &self.loaded.entities[i];
        let own = e.shape.as_ref().map_or(e.def.as_str(), |s| s.orig.def.as_str());
        if form.is_empty() || form == own {
            if e.shape.is_some() {
                self.revert_npc(i, 0);
            }
            return;
        }
        if form == e.def {
            return;
        }
        if self.project.db.character(form).is_none() {
            crate::say!(Events, "Change shape: no character '{form}'");
            return;
        }
        if e.shape.is_some() {
            self.revert_npc(i, 0);
        }
        let hp = self.hp_of(&self.loaded.entities[i]);
        self.shape_npc(i, form, CHANGED, 0.0);
        if let Some(s) = self.loaded.entities[i].shape.as_mut().filter(|_| keep_hp) {
            s.keep_hp = true;
            self.set_hp_at(i, hp.clamp(1, self.loaded.entities[i].max_hp.max(1)));
        }
    }

    // ------------------------------------------------------------------ choosing

    /// Opens the window with the beasts of `pick` (in a fight the choice window, else the action
    /// bar's list). Err when the hero knows none.
    pub(super) fn ask_shape(&mut self, pick: ShapePick) -> Result<(), &'static str> {
        if pick.forms.is_empty() {
            return Err("You know no beast of that kind");
        }
        let rows: Vec<(String, String, String)> = pick
            .forms
            .iter()
            .map(|id| {
                let name = self.project.db.character(id).map_or(id.clone(), |c| crate::lang::tr(&c.name));
                let detail = self.project.db.character(id).and_then(|c| c.stats.as_ref()).map_or(String::new(), |b| format!("{} {}, {} {}, {} {}", crate::lang::tr_ui("CR"), b.cr, b.hp, crate::lang::tr_ui("HP"), crate::lang::tr_ui("AC"), b.ac));
                (name, detail, id.clone())
            })
            .collect();
        self.windows.shape_pick = Some(pick);
        if self.fight.is_some() {
            use super::turns::menu::{MenuKind, MenuPick, MenuRow};
            let rows = rows.into_iter().map(|(label, detail, id)| MenuRow { label, detail, why: None, pick: MenuPick::Shape(id) }).collect();
            self.open_fight_menu(MenuKind::Shape, rows);
        } else {
            let rows = rows.into_iter().map(|(label, detail, id)| super::actionbar::BarRow { label, detail, why: None, pick: super::actionbar::BarPick::Shape(id) }).collect();
            let title = self.windows.shape_pick.as_ref().map_or(String::new(), |p| p.title.clone());
            self.open_bar_list(crate::menus::BarEntry::Custom { label: title, function: String::new(), detail: String::new() }, rows);
        }
        Ok(())
    }

    /// The beast chosen in the window: the shape starts (Wild Shape's use and action are spent).
    pub(super) fn pick_shape(&mut self, form: &str) {
        let Some(p) = self.windows.shape_pick.take() else { return };
        if !p.forms.iter().any(|f| f == form) {
            return;
        }
        if let Some(act) = &p.act {
            self.pay_class_act(p.who, act);
        }
        // (The hero's shape is on his record alone, a member's changes its entity too.)
        match p.who.npc() {
            Some(uid) if p.act.is_none() => {
                if let Some(i) = self.uid_index(uid) {
                    self.polymorph(i, form, &p.source, p.seconds);
                }
            }
            Some(uid) => self.shape_member(uid, form, &p.source, p.seconds, p.temp_hp.unwrap_or(0)),
            None => self.shape_hero(form, &p.source, p.seconds, p.keep_mind, p.temp_hp),
        }
    }

    /// Wild Shape (`ActEffect::Shape`) of the hero or of a party member on its turn (0.44): the window with the
    /// beasts its level allows (those the party knows), or, already in a shape, back to its own.
    pub(super) fn wild_shape(&mut self, who: Who, act: &crate::classes::ClassAct) -> Result<(), &'static str> {
        let crate::classes::ActEffect::Shape { max_cr, fly_from, swim_from, hours_per_level } = &act.effect else { return Err("No such class action") };
        match who.npc() {
            None if self.world.hero.shape.is_some() => {
                self.revert_hero();
                return Ok(());
            }
            Some(uid) if self.member_shape(who).is_some() => {
                self.revert_member(uid);
                return Ok(());
            }
            _ => {}
        }
        let level = act.level.max(1);
        let cr = max_cr.iter().filter(|(l, _)| *l <= level).filter_map(|(_, c)| crate::srd::encounter::parse_cr(c)).fold(-1.0f32, f32::max);
        if cr < 0.0 {
            return Err("Not at this level");
        }
        let forms = self.known_beasts(cr, level >= *fly_from, level >= *swim_from);
        let hours = ((hours_per_level * level as f32).floor()).max(1.0);
        // (SRD 5.2.1: the druid keeps their hit points and gains the level in temporary ones.)
        self.ask_shape(ShapePick { who, act: Some(act.id.clone()), source: act.id.clone(), seconds: hours * HOUR, keep_mind: true, temp_hp: Some(level as i32), forms, title: act.name.clone() })
    }

    /// The window closed without a choice: a spell on someone else (Polymorph) is cast and takes the beast the AI would, one
    /// on the hero and Wild Shape are left.
    pub(super) fn leave_shape_pick(&mut self) {
        let Some(p) = self.windows.shape_pick.take().filter(|p| p.act.is_none() && !p.who.is_hero()) else { return };
        // (Those offered are listed the strongest first.)
        let foe = self.fight.as_ref().is_some_and(|c| c.fighter(p.who).is_some_and(|f| f.side != Side::Party));
        if let (Some(form), Some(i)) = (if foe { p.forms.last() } else { p.forms.first() }, self.who_index(p.who)) {
            self.polymorph(i, form, &p.source, p.seconds);
        }
    }

    /// A spell's *Shape* part on `target` by `caster` (Polymorph): a caster the player plays chooses among the beasts the
    /// party knows, whoever the target is (0.45); the AI's makes a foe the weakest beast it may, an ally the strongest (so
    /// does the player's as long as the party knows none).
    pub(super) fn spell_shape(&mut self, caster: Who, target: Who, kinds: Forms, source: &str, seconds: f32) {
        let cr = crate::srd::encounter::parse_cr(kinds.max_cr).unwrap_or_else(|| self.level_or_cr(target));
        let foe = self.fight.as_ref().is_some_and(|c| c.fighter(caster).map(|f| f.side) != c.fighter(target).map(|f| f.side));
        let mut forms = self.all_beasts(kinds, cr);
        let played = self.in_party(caster) && self.fight.as_ref().and_then(|c| c.fighter(caster)).is_none_or(|f| !f.ai);
        let known = if played { self.known_forms(kinds, cr, true, true) } else { Vec::new() };
        if played && (target == Who::HERO || !known.is_empty()) {
            let title = self.project.db.spell(source.split('@').next().unwrap_or("")).map_or(String::new(), |d| d.name.clone());
            if let Err(why) = self.ask_shape(ShapePick { who: target, act: None, source: source.to_string(), seconds, keep_mind: false, temp_hp: None, forms: known, title }) {
                self.shape_note(tr_ui(why).into_owned());
            }
            return;
        }
        if foe {
            forms.reverse();
        }
        let Some(form) = forms.first().cloned() else { return };
        match target {
            Who::HERO => self.shape_hero(&form, source, seconds, false, None),
            _ => {
                if let Some(i) = self.who_index(target) {
                    self.polymorph(i, &form, source, seconds);
                }
            }
        }
    }

    /// Character `i` takes beast `form`'s shape by a spell (SRD 5.2.1, *Polymorph*): its own hit points stay, and the shape
    /// lives on temporary ones, as many as the beast has hit points (or those it had, when they are more).
    fn polymorph(&mut self, i: usize, form: &str, source: &str, seconds: f32) {
        // (Two shapes don't stack: the one before ends.)
        if self.loaded.entities[i].shape.is_some() {
            self.revert_npc(i, 0);
        }
        let who = self.loaded.entities[i].who();
        let own_temp = self.temp_hp_of(who);
        self.shape_npc(i, form, source, seconds);
        let e = &mut self.loaded.entities[i];
        let Some(s) = e.shape.as_mut() else { return };
        s.temp = Some(own_temp.max(e.max_hp).max(1));
        s.keep_hp = true;
        (e.max_hp, e.max_hp_lost, e.own_hp) = (s.orig.max_hp, s.orig.max_hp_lost, s.orig.own_hp);
        if let Some(sheet) = self.sheet_mut(who) {
            sheet.temp_hp = 0;
        } else {
            self.fx_mut(who).into_iter().for_each(|x| x.temp_hp = 0);
        }
    }

    // ------------------------------------------------------------------ summons

    /// A free tile at or around `t` (rings outward, up to 3 tiles).
    fn free_tile_near(&self, t: TilePos, taken: &[TilePos]) -> Option<TilePos> {
        let ts = self.ts();
        let busy = |p: TilePos| {
            taken.contains(&p) || feet_tile(self.player().pos, ts) == p || self.loaded.entities.iter().any(|e| e.active && e.solid && e.kind == EntityKind::Character && feet_tile(e.body.pos, ts) == p) || self.who_at(p).is_some()
        };
        for r in 0..=3i32 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = (t.0 + dx, t.1 + dy);
                    if !self.tile_blocks_npc(p.0, p.1) && !busy(p) {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    /// `count` creatures of `creature` appear around tile `at` (next to the caster, or where the
    /// spell was aimed), on `caster`'s side, for `seconds` (0 =
    /// until they drop to 0 HP or the map is left).
    /// `block`: its stat block as summoned (`SummonScale`), else its definition's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn summon(&mut self, caster: Who, at: TilePos, creature: &str, count: u32, source: &str, seconds: f32, block: Option<StatBlock>) {
        if self.project.db.character(creature).is_none() {
            crate::say!(Game, "Summon: no character '{creature}'");
            return;
        }
        let ts = self.ts();
        let party = self.in_party(caster);
        let (hostile, faction) = match self.who_index(caster) {
            Some(i) if !party => (self.loaded.entities[i].hostile, self.loaded.entities[i].faction),
            _ => (false, None),
        };
        let mut taken = Vec::new();
        for _ in 0..count.max(1) {
            let Some(t) = self.free_tile_near(at, &taken) else { break };
            taken.push(t);
            let uid = self.spawning.next_uid;
            self.spawning.next_uid += 1;
            let pos = feet_spot(t, ts);
            let mut e = self.new_rt_entity(EntityKind::Character, creature, uid, "", pos, crate::entity::Facing::Down, true);
            e.summon = Some(Box::new(Summoned { source: source.to_string(), left: seconds, block: block.clone().map(Box::new) }));
            if let Some(b) = &block {
                (e.own_hp, e.max_hp) = (b.hp.max(1), b.hp.max(1));
            }
            e.hostile = hostile;
            if !party {
                e.faction = faction;
            }
            if party {
                // (A companion the AI plays.)
                super::companions::make_summoned(&mut e, self.next_summon_uid());
            }
            let uid = e.uid;
            self.loaded.entities.push(e);
            let i = self.loaded.entities.len() - 1;
            self.occupy(i);
            self.shape_puff(pos);
            let name = self.display_name(i);
            self.shape_note(format!("{name} {}", tr_ui("appears")));
            self.join_summoned(Who::of(uid), if party { Side::Party } else { Side::Enemy });
        }
    }

    /// A summoned creature joins the fight going on (its initiative rolled).
    fn join_summoned(&mut self, who: Who, side: Side) {
        if self.fight.is_none() {
            return;
        }
        let dex = self.who_mod(who, crate::srd::Ability::Dex);
        let init = crate::srd::dice::die(20) as i32 + dex;
        let key = self.who_key(who);
        let f = Fighter { who, key, side, init, dex, surprised: false, ai: true, saves: Default::default(), down: false, out: false, dodging: false, hidden: false, hide_total: 0, reacted: false, readied: false, readied_spell: None, grappling: None, fx: Default::default(), thrown: Vec::new(), mon: Default::default() };
        if let Some(c) = &mut self.fight {
            c.order.push(f);
        }
    }

    /// Whether what summoned `i` only makes it obey for so many hours (`SpellPart::Summon`'s `hours`: Animate Dead).
    fn obeys_by_hours(&self, i: usize) -> bool {
        let spell = self.loaded.entities[i].summon.as_ref().and_then(|s| self.project.db.spell(s.source.split('@').next().unwrap_or("")));
        spell.is_some_and(|d| d.obeyed_hours() > 0)
    }

    /// The hours summoned creature `i` obeys its caster are over ("it stops obeying any command you've given it"): it is nobody's any
    /// more, no spell renews or ends it, and it turns on the party that made it, in a fight going on too. A foe's stays what it is, a
    /// monster. It keeps its place, hit points and numbers, and gives no XP: it was no foe met, but one made.
    fn stops_obeying(&mut self, i: usize) {
        let was_party = self.loaded.entities[i].companion.is_some();
        let e = &mut self.loaded.entities[i];
        if let Some(s) = &mut e.summon {
            (s.source, s.left) = (String::new(), 0.0);
        }
        let who = e.who();
        let name = self.display_name(i);
        self.shape_note(format!("{name} {}", tr_ui("no longer obeys")));
        if !was_party {
            return;
        }
        let e = &mut self.loaded.entities[i];
        (e.companion, e.solid) = (None, true);
        e.body.move_target = None;
        self.turn_hostile(i, true);
        let seen = self.walked_body().pos;
        let ai = &mut self.loaded.entities[i].ai;
        (ai.aggro, ai.last_seen, ai.returning) = (super::nerve::ROUSED, seen, false);
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            (f.side, f.ai) = (Side::Enemy, true);
            self.start_combat(false, true);
        }
    }

    /// Summoned creature `i` is gone (its time, the spell's end, 0 HP). It stays in the list,
    /// inactive and out of everything, until the next frame starts: this is called from deep
    /// inside a fight's damage, where callers still hold entity indices.
    pub(super) fn unsummon(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        if e.summon.is_none() {
            return;
        }
        let (uid, pos) = (e.uid, e.body.pos);
        let name = self.display_name(i);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.order.iter_mut().find(|f| f.who == Who::of(uid)) {
                f.out = true;
                f.down = false;
            }
        }
        let e = &mut self.loaded.entities[i];
        (e.gone, e.active, e.own_hp) = (true, false, 0);
        (e.summon, e.companion) = (None, None);
        e.person.own_effects.clear();
        self.shape_note(format!("{name} {}", tr_ui("vanishes")));
        self.shape_puff(pos);
    }

    // ------------------------------------------------------------------ time and endings

    /// What a spell's source (`polymorph@player`) keeps going ends with it (concentration).
    pub(super) fn end_shapes_of(&mut self, source: &str) {
        if self.world.hero.shape.as_ref().is_some_and(|s| s.source == source) {
            self.revert_hero();
        }
        let members: Vec<u32> = self.loaded.entities.iter().filter(|e| self.member_shape(e.who()).is_some_and(|s| s.source == source)).map(|e| e.uid).collect();
        for uid in members {
            self.revert_member(uid);
        }
        while let Some(i) = self.loaded.entities.iter().position(|e| e.shape.as_ref().is_some_and(|s| s.source == source)) {
            self.revert_npc(i, 0);
        }
        self.end_summons_of(source);
    }

    /// The caster keeps hold of up to `n` of the creatures the spell of `source` made (`SpellPart::Reassert`: Animate Dead cast
    /// again), those whose time runs out first: `hours` from now again. How many.
    pub(super) fn reassert(&mut self, source: &str, n: usize, hours: u32) -> usize {
        let mut mine: Vec<usize> = (0..self.loaded.entities.len()).filter(|i| self.loaded.entities[*i].summon.as_ref().is_some_and(|s| s.source == source)).collect();
        mine.sort_by(|a, b| {
            let left = |i: &usize| self.loaded.entities[*i].summon.as_ref().map_or(0.0, |s| s.left);
            left(a).total_cmp(&left(b))
        });
        mine.truncate(n);
        for i in &mine {
            if let Some(s) = &mut self.loaded.entities[*i].summon {
                s.left = hours as f32 * 3600.0;
            }
        }
        mine.len()
    }

    /// How many creatures the spell of `source` made are here.
    pub(super) fn summoned_by(&self, source: &str) -> usize {
        self.loaded.entities.iter().filter(|e| e.summon.as_ref().is_some_and(|s| s.source == source)).count()
    }

    /// The creatures a spell's source (`find-familiar@player`) summoned vanish.
    pub(super) fn end_summons_of(&mut self, source: &str) {
        while let Some(i) = self.loaded.entities.iter().position(|e| e.summon.as_ref().is_some_and(|s| s.source == source)) {
            self.unsummon(i);
        }
    }

    /// Time passes for shapes and summons: `dt` seconds outside fights; in a fight a round on
    /// `only`'s turn, for what its spells keep going and for its own shape that is no spell's (Wild Shape; so a spell's too
    /// whose caster isn't in the fight).
    pub(super) fn tick_shapes(&mut self, dt: f32, only: Option<Who>) {
        let mine = |g: &Self, w: Who, source: Option<&str>| only.is_none_or(|o| source.is_some_and(|s| g.caster_in_fight(s).unwrap_or(w) == o));
        if mine(self, Who::HERO, self.world.hero.shape.as_ref().map(|s| s.source.as_str())) {
            let over = self.world.hero.shape.as_mut().is_some_and(|s| {
                if s.seconds <= 0.0 {
                    return false;
                }
                s.seconds -= dt;
                s.seconds <= 0.0
            });
            if over {
                self.revert_hero();
            }
        }
        let mut i = 0;
        while i < self.loaded.entities.len() {
            let w = self.loaded.entities[i].who();
            let e = &self.loaded.entities[i];
            let runs = [
                mine(self, w, e.shape.as_ref().map(|s| s.source.as_str())),
                mine(self, w, self.member_shape(w).map(|s| s.source.as_str())),
                mine(self, w, e.summon.as_ref().map(|s| s.source.as_str())),
            ];
            if runs == [false; 3] {
                i += 1;
                continue;
            }
            let e = &mut self.loaded.entities[i];
            let shape_over = runs[0] && e.shape.as_mut().is_some_and(|s| s.left > 0.0 && {
                s.left -= dt;
                s.left <= 0.0
            });
            if shape_over {
                self.revert_npc(i, 0);
            }
            // (A party member's Wild Shape: its time is kept with it, `CharacterState::shape`.)
            if let Some(k) = (runs[1] && self.loaded.entities[i].companion.is_some()).then(|| self.member_save_index(self.loaded.entities[i].uid)).flatten() {
                let over = self.world.party.members[k].sheet.shape.as_mut().is_some_and(|s| s.seconds > 0.0 && {
                    s.seconds -= dt;
                    s.seconds <= 0.0
                });
                if over {
                    self.revert_member(self.loaded.entities[i].uid);
                }
            }
            let e = &mut self.loaded.entities[i];
            let gone = runs[2] && e.summon.as_mut().is_some_and(|s| s.left > 0.0 && {
                s.left -= dt;
                s.left <= 0.0
            });
            if gone && self.obeys_by_hours(i) {
                self.stops_obeying(i);
            } else if gone {
                self.unsummon(i);
                continue;
            }
            i += 1;
        }
    }

    // ------------------------------------------------------------------ bits

    fn shape_note(&mut self, line: String) {
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
    }

    fn shape_puff(&mut self, pos: Vec2) {
        let ts = self.ts();
        self.effects.puffs.push((pos - vec2(0.0, ts * 0.4), 0.0));
    }

    /// `shape=` for `status`: the hero's (`wolf:11/11:3600s`, `-`) and characters' shapes
    /// (`Orc Warrior>frog:1/1`); `summons=` the summoned creatures (`owl:1/1:-`).
    pub(super) fn shapes_status(&self) -> String {
        let mut out = Vec::new();
        if let Some(s) = &self.world.hero.shape {
            out.push(format!("player>{}:{}/{}:{:.0}s", s.form, self.hp(), self.player_max_hp(), s.seconds));
        }
        for e in &self.loaded.entities {
            if let Some(s) = &e.shape {
                out.push(format!("{}>{}:{}/{}", s.orig.def, e.def, self.hp_of(e), e.max_hp));
            }
            // (A party member's Wild Shape: `lin>wolf:17/17:3600s`.)
            if let Some(s) = e.companion.as_ref().and_then(|_| self.member_shape(e.who())) {
                out.push(format!("{}>{}:{}/{}:{:.0}s", self.who_key(e.who()), s.form, self.hp_of(e), e.max_hp, s.seconds));
            }
        }
        // (A spirit summoned at a slot, `SummonScale`: its AC and attacks as cast too, `giant-insect:40/40:600s:ac16:+9x2`.)
        let scaled = |s: &Summoned| s.block.as_ref().map_or(String::new(), |b| format!(":ac{}:{}x{}", b.ac, b.attacks.first().map_or(String::new(), |a| format!("{:+}({})", a.bonus, a.dice)), b.multiattack.max(1)));
        let summons: Vec<String> = self.loaded.entities.iter().filter_map(|e| e.summon.as_ref().filter(|s| !s.source.is_empty()).map(|s| format!("{}:{}/{}:{}{}", e.def, self.hp_of(e), e.max_hp, if s.left > 0.0 { format!("{:.0}s", s.left) } else { "-".into() }, scaled(s)))).collect();
        format!("shape={} summons={}", if out.is_empty() { "-".to_string() } else { out.join(",") }, if summons.is_empty() { "-".to_string() } else { summons.join(",") })
    }
}

/// A party member's entity is drawn with `look` (a beast's), its own model kept in its link for the shape's end.
fn put_on_look(rt: &mut RtEntity, look: crate::defs::Appearance) {
    let Some(l) = rt.companion.as_mut() else { return };
    let old = std::mem::replace(&mut rt.person.appearance, look);
    if l.own_look.is_none() {
        l.own_look = Some(Box::new(old));
    }
}

#[cfg(test)]
mod tests {
    use crate::state::{HeroShape, WorldState};

    #[test]
    fn a_shape_is_saved_and_old_saves_have_none() {
        let w = WorldState { hero: crate::character::CharacterState { shape: Some(HeroShape { form: "wolf".into(), source: "wild-shape".into(), seconds: 3600.0, on_temp_hp: true, ..Default::default() }), ..Default::default() }, ..Default::default() };
        let text = w.to_ron().unwrap();
        let back = WorldState::from_ron(&text).unwrap();
        assert_eq!(back.hero.shape, w.hero.shape);
        let plain = WorldState::default().to_ron().unwrap();
        assert!(!plain.contains("shape") && WorldState::from_ron(&plain).unwrap().hero.shape.is_none());
    }

    #[test]
    fn the_library_has_wild_shape_and_the_shape_and_summon_spells() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs");
        let spells = std::fs::read_to_string(lib.join("spells.ron")).unwrap();
        let spells: Vec<crate::skills::SpellDef> = ron::from_str(&spells).unwrap();
        let parts = |id: &str| spells.iter().find(|s| s.id == id).map(|s| s.parts.clone()).unwrap_or_default();
        assert!(parts("polymorph").iter().any(|p| matches!(p, crate::skills::SpellPart::Shape { .. })));
        assert!(parts("find-familiar").iter().any(|p| matches!(p, crate::skills::SpellPart::Summon { creature, count: 1, .. } if creature == "owl")));
        // (SRD 5.2.1: Conjure Animals is a pack of spirits around the caster, no creatures.)
        assert!(parts("conjure-animals").iter().any(|p| matches!(p, crate::skills::SpellPart::Lasting { effect } if effect.follows)));
        let classes = std::fs::read_to_string(lib.join("classes.ron")).unwrap();
        assert!(classes.contains("effect: Shape("), "the druid's Wild Shape");
    }
}
