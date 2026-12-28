//! Checks outside fights (the SRD's *Using Ability Scores*): the light at the one who acts for checks by
//! sight (dim light: disadvantage, darkness: a failure; darkvision sees one step lighter),
//! companions helping (working together: advantage), group checks (half the party succeeds) and
//! contests against a character's stat block. The rolls themselves are `WorldState::check`'s.
//!
//! Who rolls (0.44): what one does (climbing, a jump's hold, picking a lock or forcing it, disarming a trap, a search,
//! noticing a trap, hiding) is rolled by the one who acts ([`Game::actor`]: the member walked alone or leading the walk,
//! else the hero: [`Game::actor_check`]); checks nobody in particular makes (a dialog's, an event's, a script's) are
//! the leader's (`WorldState::lead_check`). Since the member who leads also leads the walk, both are the same one
//! unless one of the party walks alone.

use super::who::Who;
use super::Game;
use crate::srd::check::Sight;

/// Tiles within which a companion helps the checks of the one who acts.
const HELP_TILES: f32 = 6.0;
/// Tiles around the one who acts a search reaches (props and characters; zones: those they stand in).
const SEARCH_TILES: f32 = 2.0;

impl Game {
    /// Once a frame: the light at the hero for checks by sight, and who of the party helps with
    /// which skill (out of fights; in fights *Help* is an action).
    pub(super) fn refresh_senses(&mut self) {
        // (At the one who acts, with its darkvision: a member walked alone sees by the light where it stands.)
        let sight = match super::turns::vision::obscured_by_light(self.light_at_walked()) {
            super::turns::vision::Obscured::None => Sight::Bright,
            super::turns::vision::Obscured::Light => Sight::Dim,
            super::turns::vision::Obscured::Heavy => Sight::Dark,
        };
        self.world.person.training.sight = if self.actor_darkvision() > 0 { sight.lighter() } else { sight };
        self.refresh_leading();
        let lead = self.world.party.leading.as_ref().and_then(|_| self.leader_uid());
        let mine = self.actor().npc();
        let mut help = std::collections::BTreeMap::new();
        if self.fight.is_none() {
            let ts = self.ts();
            let at = self.walked_body().pos;
            for (uid, name, pos) in self.party_members() {
                // (Near the one who acts; it doesn't help itself.)
                if pos.distance(at) > HELP_TILES * ts || Some(uid) == mine {
                    continue;
                }
                // (Skills and tools: what a check can be made with; not armor, weapons or saves.)
                for p in self.who_block(Who::of(uid)).map(|b| b.proficiencies).unwrap_or_default() {
                    let id = crate::srd::abilities::proficiency_id(&p);
                    if crate::srd::abilities::skill(&id).is_some() || crate::srd::abilities::tool(&id).is_some() {
                        help.entry(id).or_insert_with(|| name.clone());
                    }
                }
            }
            // (A member who acts or leads: the hero near it helps with what they are trained in, where nobody else does.)
            if (mine.is_some() || lead.is_some()) && self.player().pos.distance(at) <= HELP_TILES * ts {
                let hero = self.world.person.name.clone();
                for id in self.world.person.proficiencies.iter().filter(|id| crate::srd::abilities::skill(id).is_some() || crate::srd::abilities::tool(id).is_some()) {
                    help.entry(id.clone()).or_insert_with(|| hero.clone());
                }
            }
        }
        self.world.person.training.help = help;
    }

    /// The runtime uid of the member who leads, when one does and is on this map.
    pub(super) fn leader_uid(&self) -> Option<u32> {
        if self.world.party.leader.is_empty() {
            return None;
        }
        self.member_uid(&self.world.party.leader)
    }

    /// Once a frame: the hero leads again when the member who led left the party, died or went down; outside fights
    /// the leader's stat block and conditions are what the party's checks roll with (`WorldState.party.leading`).
    pub(super) fn refresh_leading(&mut self) {
        if !self.world.party.leader.is_empty() {
            let key = self.world.party.leader.clone();
            let member = self.world.party.members.iter().find(|c| crate::state::WorldState::member_key(&c.map, c.uid) == key);
            if member.is_none_or(|c| c.down.is_some()) {
                let name = member.map(|c| c.name.clone()).unwrap_or_default();
                crate::say!(Game, "the hero leads again ({} no longer can)", if name.is_empty() { key.as_str() } else { name.as_str() });
                self.world.hero_leads();
            }
        }
        let lead = self.leader_uid().filter(|_| self.fight.is_none()).and_then(|uid| {
            let i = self.loaded.entities.iter().position(|e| e.uid == uid && e.active)?;
            let block = self.who_block(Who::of(uid))?;
            Some(crate::state::Leading { name: self.display_name(i), block, effects: self.who_conditions(Who::of(uid)).to_vec() })
        });
        self.world.party.leading = lead;
    }

    /// Makes party member `uid` (runtime) the leader, or the hero (`None`). Refused, with a message, for one who is
    /// down. Returns whether the lead changed.
    pub(super) fn set_leader_uid(&mut self, uid: Option<u32>) -> bool {
        let Some(uid) = uid else {
            if self.world.party.leader.is_empty() {
                return false;
            }
            self.world.hero_leads();
            self.ui.toast(crate::lang::tr_ui("You lead the party again.").into_owned());
            return true;
        };
        let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid && e.companion.is_some()) else { return false };
        let name = self.display_name(i);
        if self.is_down(i) {
            self.ui.toast(crate::lang::tr_ui("{} can't lead now.").replacen("{}", &name, 1));
            return false;
        }
        let Some(key) = self.member_key(uid) else { return false };
        if self.world.party.leader == key {
            return false;
        }
        self.world.party.leader = key;
        self.refresh_leading();
        self.ui.toast(crate::lang::tr_ui("{} leads the party.").replacen("{}", &name, 1));
        true
    }

    /// What `set_leader()` may make lead, for the script host: each member on this map who can act, by its key, with
    /// what its checks roll with (none in a fight: the leader matters outside fights).
    pub(super) fn lead_options(&self) -> Vec<(String, crate::state::Leading)> {
        if self.fight.is_some() {
            return Vec::new();
        }
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].active && self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()) && !self.is_down(i))
            .filter_map(|i| {
                let uid = self.loaded.entities[i].uid;
                let lead = crate::state::Leading { name: self.display_name(i), block: self.who_block(Who::of(uid))?, effects: self.who_conditions(Who::of(uid)).to_vec() };
                Some((self.member_key(uid)?, lead))
            })
            .collect()
    }

    /// `leader=` for status: "player", or the leading member's name (as scripts name it).
    pub(super) fn leader_status(&self) -> String {
        self.world.leader_name()
    }

    /// The companions on this map who can act (not down): uid, the name messages use, position.
    fn party_members(&self) -> Vec<(u32, String, gfx::prelude::Vec2)> {
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && super::companions::up_in(&self.world, e)
            })
            .map(|i| (self.loaded.entities[i].uid, self.display_name(i), self.loaded.entities[i].body.pos))
            .collect()
    }

    /// The companions on the map who can act, with their stat blocks (group checks).
    pub(super) fn party_blocks(&self) -> Vec<(String, crate::srd::StatBlock)> {
        self.party_members().into_iter().filter_map(|(uid, name, _)| Some((name, self.who_block(Who::of(uid))?))).collect()
    }

    /// A group check (*Group check*): the hero and every companion on the map who can act.
    pub(super) fn group_check(&mut self, what: &str, dc: i32) -> bool {
        let others = self.party_blocks();
        self.world.group_check(what, dc, &others)
    }

    /// A contest (*Contest*) against the character `target` on this map (false without it).
    pub(super) fn contest(&mut self, what: &str, target: &str, against: &str, owner: Option<u32>) -> bool {
        let Some(i) = self.entity_index(target, owner) else {
            crate::say!(Events, "Contest: no character '{target}' on this map");
            return false;
        };
        let (uid, name) = (self.loaded.entities[i].uid, self.display_name(i));
        let Some(block) = self.who_block(Who::of(uid)) else { return false };
        // (In a Zone of Truth no lie passes its lips.)
        let theirs = if against.trim().is_empty() { what } else { against };
        if theirs.trim().eq_ignore_ascii_case("deception") && crate::srd::conditions::buffs(self.who_conditions(Who::of(uid))).any(|b| *b == crate::srd::conditions::Buff::Truthful) {
            return true;
        }
        self.world.contest(what, &name, &block, against)
    }

    /// A check the one who acts makes by doing something (climbing, a lock, a trap): the hero's own
    /// ([`crate::state::WorldState::check`]), or the member's with its own stat block, conditions and boons, by the
    /// light where it stands and helped by the party near it (`who_check`). Remembered for *Check passed*.
    pub(super) fn actor_check(&mut self, what: &str, dc: i32, mode: crate::srd::Mode) -> Option<crate::srd::RollRecord> {
        match self.actor() {
            Who::HERO => self.world.check(what, dc, mode, false),
            who => {
                let rec = self.who_check_with(who, what, dc, false, mode)?;
                self.world.dice.last_check = Some(rec.clone());
                Some(rec)
            }
        }
    }

    /// [`Game::actor_check`] without a DC (a search): the total, into the roll log.
    pub(super) fn actor_roll_check(&mut self, what: &str) -> Option<crate::srd::RollRecord> {
        match self.actor() {
            // (The hero rolls with his own scores and training; a member with its stat block, through `who_check`.)
            Who::HERO => self.world.roll_check(what),
            who => {
                let mut rec = self.who_check(who, what, 0, false)?;
                rec.success = None;
                if let Some(r) = self.world.dice.rolls.last_mut() {
                    (r.success, r.dc) = (None, 0);
                }
                Some(rec)
            }
        }
    }

    /// The passive score of the one who acts in `what` (noticing a trap): the hero's (`WorldState::passive`), a
    /// member's 10 + its bonus (0 in darkness, where a check by sight fails).
    pub(super) fn actor_passive(&self, what: &str) -> i64 {
        match self.actor() {
            Who::HERO => self.world.passive(what).unwrap_or(0),
            who => {
                let Some(spec) = crate::srd::Spec::parse(what, false) else { return 0 };
                let name = self.who_name(who);
                let (mode, fails, _) = self.world.terms_of(&spec, crate::srd::Mode::Normal, self.who_conditions(who), Some(&name));
                if fails {
                    return 0;
                }
                crate::srd::check::passive_value(self.check_bonus(who, what), mode)
            }
        }
    }

    /// Search (the action bar): the one who acts rolls Perception (dim light, darkness and help apply), a
    /// minute passes, and the *Searched* triggers of the zones it stands in and of the props and
    /// characters within 2 tiles of it fire (*Search found* compares the roll). "You find nothing."
    /// when none of them runs.
    pub(super) fn search(&mut self) {
        if self.fight.is_some() {
            self.ui.toast(crate::lang::tr_ui("In a fight: use the action bar").into_owned());
            return;
        }
        if self.events.runner.busy() {
            return;
        }
        let total = self.actor_roll_check("perception").map_or(0, |r| r.total);
        self.world.person.last_search = Some(total);
        self.pass_hours(1.0 / 60.0);
        let (ts, at) = (self.ts(), self.walked_body().pos);
        let mut zones: Vec<u32> = self.events.zones_inside.iter().copied().collect();
        zones.sort();
        let near: Vec<u32> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.active && matches!(e.kind, crate::entity::EntityKind::Prop | crate::entity::EntityKind::Character) && e.companion.is_none() && e.body.pos.distance(at) <= SEARCH_TILES * ts)
            .map(|e| e.uid)
            .collect();
        // Traps within reach whose DC the roll reaches are found.
        let mut found = self.search_traps(total);
        for uid in zones {
            found |= self.fire(crate::events::GameEvent::Search, super::Source::Zone(uid));
        }
        for uid in near {
            found |= self.fire(crate::events::GameEvent::Search, super::Source::Entity(uid));
        }
        if !found {
            self.ui.toast(crate::lang::tr_ui("You find nothing.").into_owned());
        }
    }

    /// `search=` for status: the last search's total (`-` = none yet).
    pub(super) fn search_status(&self) -> String {
        self.world.person.last_search.map_or("-".into(), |t| t.to_string())
    }

    /// `senses=` for status: the light at the one who acts for sight checks (`light:dim`, `:darkvision`)
    /// and who helps with what (`help:athletics=Finn,…`).
    pub(super) fn senses_status(&self) -> String {
        let t = &self.world.person.training;
        let dv = if self.actor_darkvision() > 0 { ":darkvision" } else { "" };
        let help: Vec<String> = t.help.iter().map(|(k, v)| format!("{k}={v}")).collect();
        // (The hero's special senses: spells, items.)
        let see: Vec<String> = crate::srd::conditions::Sense::ALL
            .into_iter()
            .filter(|s| *s != crate::srd::conditions::Sense::Darkvision)
            .filter_map(|s| match self.sense_of(super::who::Who::HERO, s) {
                0 => None,
                u32::MAX => Some(s.id().replace(' ', "_")),
                f => Some(format!("{}{f}", s.id().replace(' ', "_"))),
            })
            .collect();
        format!("light:{}{dv} help:{}{}", t.sight.word(), if help.is_empty() { "-".into() } else { help.join(",") }, if see.is_empty() { String::new() } else { format!(" see:{}", see.join(",")) })
    }
}
