//! Whoever speaks (0.44): an event has a subject, the one who set it off ([`ActionCtx::subject`]). Talking to
//! someone, using or opening something, walking into or out of a zone, a lock, a trap, a search, a corpse looted: the
//! one who acts ([`Game::actor`]: the member walked alone or leading the walk, in a fight the one whose turn it is,
//! else the hero); an item used: whoever used it. Events nobody in particular sets off (a timer, the clock, a map's
//! start, a quest step, a fight's start, a script from the console) have none and read the hero. The subject stays with
//! every action the event queues (its choices, the actions they lead to, a script's), so a whole conversation is the
//! speaker's: its conditions read the speaker ([`crate::events::speaker::Speaker`]), *Give item* and *Take item* use
//! its bag, *Heal player* heals it, an *Ability check* is its own, `{speaker}` names it and the dialog box says who
//! answers. The purse, quests, flags, variables, reputation and experience stay the party's.

use super::who::Who;
use super::Game;
use crate::events::runner::ActionCtx;
use crate::events::speaker::Speaker;
use crate::events::{Cond, GameEvent};

impl Game {
    /// Who set `ev` off: whoever used the item of a *Use item* (a member using its own, else the hero); for what the one
    /// who acts does (talking, opening, a zone, a lock, a trap, a search, a corpse) that one; nobody for the rest.
    pub(super) fn event_subject(&self, ev: &GameEvent) -> Option<Who> {
        match ev {
            GameEvent::UseItem { .. } => Some(self.item_user.map_or(Who::HERO, Who::of)),
            GameEvent::Interact | GameEvent::Enter | GameEvent::Leave | GameEvent::Unlock | GameEvent::Lock | GameEvent::Search | GameEvent::TrapSprung | GameEvent::TrapDisarmed | GameEvent::Looted => Some(self.subject_who(self.actor())),
            _ => None,
        }
    }

    /// `who` as an event's subject: one of the party, anyone else as the hero.
    pub(super) fn subject_who(&self, who: Who) -> Who {
        if self.in_party(who) { who } else { Who::HERO }
    }

    /// What the conditions and scripts read about party member `uid` (None: no member by that uid here).
    pub(super) fn speaker_of(&self, uid: u32) -> Option<Speaker> {
        let i = self.loaded.entities.iter().position(|e| e.uid == uid && e.companion.is_some())?;
        let e = &self.loaded.entities[i];
        let who = Who::of(uid);
        let block = self.who_block(who).unwrap_or_default();
        let shown = self.display_name(i);
        let (hp, max_hp) = self.who_hp(who);
        let race = self.project.db.character(&e.def).map(|d| d.race.clone()).unwrap_or_default();
        let race_parent = self.project.db.race(&race).map(|r| r.parent.clone()).unwrap_or_default();
        let mut spells = self.known_of(who);
        spells.extend(self.prepared_of(who));
        Some(Speaker {
            uid,
            name: self.who_key(who),
            shown: shown.clone(),
            items: self.bag_of(e).into_iter().chain(self.gear_of(e).stacks()).filter(|s| s.count > 0).map(|s| (s.item.clone(), s.count)).collect(),
            bag: self.sheet(who).map(|s| s.inventory.clone()).unwrap_or_default(),
            spells,
            level: self.who_class_level(who),
            classes: self.who_classes(who),
            attuned: self.attuned_of(who),
            feats: self.who_feats(who).into_iter().map(|f| f.id).collect(),
            alignment: self.companion_alignment(i).unwrap_or(crate::alignment::Alignment::Unaligned),
            hp,
            max_hp,
            abilities: block.abilities,
            sex: self.member_sex(uid).unwrap_or_default(),
            race,
            race_parent,
            effects: self.who_conditions(who).to_vec(),
            diseases: self.member_save_index(uid).map(|k| self.world.companions[k].sheet.diseases.iter().map(|d| d.id.clone()).collect()).unwrap_or_default(),
            lead: crate::state::Leading { name: shown, block, effects: self.who_conditions(who).to_vec() },
        })
    }

    /// A condition of an event party member `uid` set off, as it reads that member (`None`: the hero's or the party's).
    pub(super) fn member_cond(&mut self, uid: u32, cond: &Cond) -> Option<bool> {
        let s = self.speaker_of(uid)?;
        s.condition(cond, &self.world)
    }

    /// An event's *Ability check* by its subject: a member's with its own stat block (a saving throw too), the hero's
    /// own, or the leader's check (the hero's save) when nobody set the event off.
    pub(super) fn check_by_subject(&mut self, subject: Option<Who>, what: &str, save: bool, dc: i32, mode: crate::srd::Mode) -> bool {
        let rec = match subject.and_then(Who::npc).and_then(|uid| self.speaker_of(uid)) {
            Some(s) => self.world.check_as(&s.lead, what, dc, mode, save),
            None if save || subject == Some(Who::HERO) => self.world.check(what, dc, mode, save),
            None => self.world.lead_check(what, dc, mode),
        };
        rec.is_some_and(|r| r.success == Some(true))
    }

    /// Before an action of an event runs (or its script): `{speaker}` and the scripts' `speaker()`, `has_item()`… mean
    /// its subject.
    pub(super) fn enter_subject(&mut self, ctx: &ActionCtx) {
        let s = ctx.member().and_then(|uid| self.speaker_of(uid));
        self.world.speaker = s.as_ref().map_or(String::new(), |s| s.shown.clone());
        self.world.speaker_sex = s.as_ref().map(|s| s.sex);
        self.scripts.set_speaker(s);
    }

    /// Party member `uid`'s sex (its definition's, else by its look); None: no member by that uid here.
    pub(super) fn member_sex(&self, uid: u32) -> Option<crate::state::Sex> {
        let e = self.loaded.entities.iter().find(|e| e.uid == uid && e.companion.is_some())?;
        Some(self.project.db.character(&e.def).map_or(crate::state::Sex::Male, |d| self.project.db.character_sex(d)))
    }

    /// Whom the open question is answered by when a party member set it off: its name (the dialog box says it before
    /// the answers); "" for the hero.
    pub(super) fn answerer(&self, ctx: &ActionCtx) -> String {
        ctx.member().and_then(|uid| self.loaded.entities.iter().position(|e| e.uid == uid)).map_or(String::new(), |i| self.display_name(i))
    }
}
