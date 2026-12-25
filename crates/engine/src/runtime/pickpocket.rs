//! Picking pockets (0.45): a Dexterity (Sleight of Hand) check of the one who acts ([`Game::actor`]) against the passive
//! Perception of a character (no beast, ooze or plant, unless it carries something). What it carries can be taken, never what it wears or holds: all its coins, else one of the first
//! thing. Beside someone while sneaking, E asks whether to talk or to try it; scripts and events try it with
//! `pick_pocket(NAME)`; in a fight Fast Hands does with a Bonus Action (`ActEffect::PickPocket`). The character's own
//! *Pocket picked* and *Pocket: caught* triggers say how it went; one who caught a hand says so and is on guard until the map is left.

use super::who::Who;
use super::{Game, Source};
use crate::entity::EntityKind;
use crate::events::{runner, runner::ActionHost, Action, GameEvent};
use crate::lang::tr_ui;

/// The variable of the question beside someone (taken away once it is answered).
const POCKET_ANSWER: &str = "_pocket_answer";
/// How much less someone asleep notices (SRD 5.2.1: Disadvantage takes 5 from a passive score).
const ASLEEP: i32 = 5;
/// The creature types that wear nothing with a pocket.
const NO_CLOTHES: [&str; 6] = ["beast", "ooze", "plant", "dragon", "elemental", "swarm"];

/// The question asked and who is on guard.
#[derive(Default)]
pub(super) struct Pockets {
    /// Whose pocket the open question is about (uid).
    ask: Option<u32>,
    /// The one *Talk* was chosen for: the ordinary interaction follows.
    talk: Option<u32>,
    /// Who caught a hand in its pocket (uids), until the map is left.
    guard: Vec<u32>,
}

impl Game {
    /// Why nobody's hand goes into character `i`'s pocket (None: it can be tried).
    fn no_pocket(&self, i: usize) -> Option<&'static str> {
        let e = &self.loaded.entities[i];
        let who = e.who();
        if !e.active || e.kind != EntityKind::Character || e.lying.corpse.is_some() || self.in_party(who) {
            return Some("No pocket to pick");
        }
        if self.wears_nothing(who) && e.person.things.inventory.is_empty() {
            return Some("No pocket to pick");
        }
        self.pockets.guard.contains(&e.uid).then_some("On guard against a second try")
    }

    /// E on character `i` while sneaking: asks whether to talk or to pick the pocket. False when that isn't asked (nobody
    /// sneaks, no pocket, a foe) or when the answer was *Talk* (the ordinary interaction follows).
    pub(super) fn ask_pocket(&mut self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        let uid = e.uid;
        if self.pockets.talk.take() == Some(uid) || e.kind != EntityKind::Character || e.hostile || self.fight.is_some() || !self.sneaking() || self.waits_here(i) || self.no_pocket(i).is_some() {
            return false;
        }
        if self.events.runner.busy() || self.ui.dialog_open() {
            return true;
        }
        let options = ["Talk", "Pick the pocket", "Leave it"].iter().map(|o| tr_ui(o).into_owned()).collect();
        let ask = Action::Choice { speaker: String::new(), text: self.display_name(i), options, var: POCKET_ANSWER.into(), shown_if: Vec::new() };
        self.world.set_var(POCKET_ANSWER, -1);
        self.events.runner.push(&[ask], &runner::ActionCtx { owner: Some(uid), ..Default::default() });
        self.pockets.ask = Some(uid);
        true
    }

    /// Acts on that question once it is answered.
    pub(super) fn pocket_answered(&mut self) {
        let Some(uid) = self.pockets.ask else { return };
        if self.events.runner.busy() || self.ui.dialog_open() {
            return;
        }
        self.pockets.ask = None;
        let answer = self.world.var(POCKET_ANSWER);
        self.world.story.vars.remove(POCKET_ANSWER);
        let Some(i) = self.uid_index(uid).filter(|i| self.loaded.entities[*i].active) else { return };
        match answer {
            0 => {
                self.pockets.talk = Some(uid);
                self.interact_entity(i);
                self.pockets.talk = None;
            }
            1 => {
                if let Err(why) = self.pick_pocket(i) {
                    self.ui.toast(tr_ui(why).into_owned());
                }
            }
            _ => {}
        }
    }

    /// The one who acts tries character `i`'s pocket: its Dexterity (Sleight of Hand) check against `i`'s passive Perception
    /// (5 less asleep), then `i`'s trigger. Whether it went unnoticed; Err: there is nothing to try.
    pub(super) fn pick_pocket(&mut self, i: usize) -> Result<bool, &'static str> {
        if let Some(why) = self.no_pocket(i) {
            return Err(why);
        }
        let (uid, name) = (self.loaded.entities[i].uid, self.display_name(i));
        let asleep = if self.npc_pose(i) == "lie" { ASLEEP } else { 0 };
        let dc = self.passive_of(Who::of(uid)) - asleep;
        let went = self.actor_check("sleight-of-hand", dc, crate::srd::Mode::Normal).is_some_and(|r| r.success == Some(true));
        if went {
            let got = self.empty_pocket(i);
            self.ui.toast(if got.is_empty() {
                tr_ui("{}: nothing in the pockets.").replacen("{}", &name, 1)
            } else {
                tr_ui("From {}'s pocket: {}.").replacen("{}", &name, 1).replacen("{}", &got.join(", "), 1)
            });
            self.fire(GameEvent::PocketPicked, Source::Entity(uid));
        } else {
            self.pockets.guard.push(uid);
            self.ui.toast(tr_ui("{} catches the hand in the pocket.").replacen("{}", &name, 1));
            // (Only the one whose pocket it was minds, and what has no words says nothing. What else it costs is content: the
            // starter library's `pocket_caught()`.)
            let who = Who::of(uid);
            if !self.wears_nothing(who) {
                self.start_bark(who, &[tr_ui("Hey! Get your hand out of my pocket!").into_owned()], 0.0);
            }
            self.fire(GameEvent::PocketNoticed, Source::Entity(uid));
        }
        Ok(went)
    }

    /// Whether `who` is of a kind that wears nothing with a pocket (and has no words either).
    fn wears_nothing(&self, who: Who) -> bool {
        let kind = self.who_kind(who).to_lowercase();
        NO_CLOTHES.iter().any(|k| kind.starts_with(k))
    }

    /// Takes all coins character `i` carries, else one of the first thing, for the one who acts (what doesn't fit into its bag
    /// falls to its feet). What was taken, named.
    fn empty_pocket(&mut self, i: usize) -> Vec<String> {
        let who = self.actor();
        let coin = |g: &Game, item: &str| g.world.coin_worth(item).is_some();
        let bag = &self.loaded.entities[i].person.things.inventory;
        let mut take: Vec<crate::inventory::ItemStack> = bag.iter().filter(|s| s.count > 0 && coin(self, &s.item)).cloned().collect();
        if take.is_empty() {
            take.extend(bag.iter().find(|s| s.count > 0).map(|s| crate::inventory::ItemStack { count: 1, ..s.clone() }));
        }
        let mut names = Vec::new();
        for s in take {
            let list = &mut self.loaded.entities[i].person.things.inventory;
            if let Some(from) = list.iter_mut().find(|x| x.item == s.item && x.spent == s.spent && x.count > 0) {
                from.count -= s.count;
            }
            list.retain(|x| x.count > 0);
            let (item, n) = (s.item.clone(), s.count);
            names.push(if n > 1 { format!("{n} x {}", crate::lang::tr(&self.item_name(&item))) } else { crate::lang::tr(&self.item_name(&item)) });
            // (One with used charges keeps them; coins go into the purse.)
            let left = if s.spent > 0 { self.bag_add(who, s) } else { self.who_gets(who, &item, n) };
            if who.is_hero() && left < n {
                self.item_given(&item, n - left, 0);
            }
            if left > 0 {
                let at = self.who_index(who).map_or(self.player().pos, |m| self.loaded.entities[m].body.pos);
                self.place_drop(&item, left, at);
            }
        }
        if !names.is_empty() {
            self.persist_npc_items(i);
        }
        names
    }
}
