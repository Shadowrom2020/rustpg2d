//! Checks outside fights (the SRD's *Using Ability Scores*): the light at the hero for checks by
//! sight (dim light: disadvantage, darkness: a failure; darkvision sees one step lighter),
//! companions helping (working together: advantage), group checks (half the party succeeds) and
//! contests against a character's stat block. The rolls themselves are `WorldState::check`'s.

use super::turns::Who;
use super::Game;
use crate::srd::check::Sight;

/// Tiles within which a companion helps the hero's checks.
const HELP_TILES: f32 = 6.0;
/// Tiles around the hero a search reaches (props and characters; zones: those they stand in).
const SEARCH_TILES: f32 = 2.0;

impl Game {
    /// Once a frame: the light at the hero for checks by sight, and who of the party helps with
    /// which skill (out of fights; in fights *Help* is an action).
    pub(super) fn refresh_senses(&mut self) {
        let sight = match super::turns::vision::obscured_by_light(self.light_at_player()) {
            super::turns::vision::Obscured::None => Sight::Bright,
            super::turns::vision::Obscured::Light => Sight::Dim,
            super::turns::vision::Obscured::Heavy => Sight::Dark,
        };
        self.world.training.sight = if self.darkvision_ft() > 0 { sight.lighter() } else { sight };
        self.refresh_leading();
        let lead = self.world.leading.as_ref().and_then(|_| self.leader_uid());
        let mut help = std::collections::BTreeMap::new();
        if self.fight.is_none() {
            let ts = self.ts();
            // (A member who leads: the hero helps with what they are trained in.)
            if lead.is_some() {
                let hero = self.world.player_name.clone();
                for id in self.world.proficiencies.iter().filter(|id| crate::srd::abilities::skill(id).is_some() || crate::srd::abilities::tool(id).is_some()) {
                    help.insert(id.clone(), hero.clone());
                }
            }
            for (uid, name, pos) in self.party_members() {
                // (The leader doesn't help itself.)
                if pos.distance(self.player.pos) > HELP_TILES * ts || Some(uid) == lead {
                    continue;
                }
                // (Skills and tools: what a check can be made with; not armor, weapons or saves.)
                for p in self.who_block(Who::Npc(uid)).map(|b| b.proficiencies).unwrap_or_default() {
                    let id = crate::srd::abilities::proficiency_id(&p);
                    if crate::srd::abilities::skill(&id).is_some() || crate::srd::abilities::tool(&id).is_some() {
                        help.entry(id).or_insert_with(|| name.clone());
                    }
                }
            }
        }
        self.world.training.help = help;
    }

    /// The runtime uid of the member who leads, when one does and is on this map.
    pub(super) fn leader_uid(&self) -> Option<u32> {
        if self.world.leader.is_empty() {
            return None;
        }
        self.member_uid(&self.world.leader)
    }

    /// Once a frame: the hero leads again when the member who led left the party, died or went down; outside fights
    /// the leader's stat block and conditions are what the party's checks roll with (`WorldState::leading`).
    pub(super) fn refresh_leading(&mut self) {
        if !self.world.leader.is_empty() {
            let key = self.world.leader.clone();
            let member = self.world.companions.iter().find(|c| crate::state::WorldState::member_key(&c.map, c.uid) == key);
            if member.is_none_or(|c| c.down.is_some() || c.dead_at.is_some()) {
                let name = member.map(|c| c.name.clone()).unwrap_or_default();
                eprintln!("[game] the hero leads again ({} no longer can)", if name.is_empty() { key.as_str() } else { name.as_str() });
                self.world.hero_leads();
            }
        }
        let lead = self.leader_uid().filter(|_| self.fight.is_none()).and_then(|uid| {
            let i = self.loaded.entities.iter().position(|e| e.uid == uid && e.active)?;
            let block = self.who_block(Who::Npc(uid))?;
            Some(crate::state::Leading { name: self.display_name(i), block, effects: self.loaded.entities[i].effects.clone() })
        });
        self.world.leading = lead;
    }

    /// Makes party member `uid` (runtime) the leader, or the hero (`None`). Refused, with a message, for one who is
    /// down. Returns whether the lead changed.
    pub(super) fn set_leader_uid(&mut self, uid: Option<u32>) -> bool {
        let Some(uid) = uid else {
            if self.world.leader.is_empty() {
                return false;
            }
            self.world.hero_leads();
            self.ui.toast(crate::lang::tr_ui("You lead the party again.").into_owned());
            return true;
        };
        let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid && e.companion.is_some()) else { return false };
        let name = self.display_name(i);
        if self.is_down(i) || self.companion_dead_at(i).is_some() {
            self.ui.toast(crate::lang::tr_ui("{} can't lead now.").replacen("{}", &name, 1));
            return false;
        }
        let Some(key) = self.member_key(uid) else { return false };
        if self.world.leader == key {
            return false;
        }
        self.world.leader = key;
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
            .filter(|&i| self.loaded.entities[i].active && self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.down.is_none() && !l.map.is_empty()))
            .filter_map(|i| {
                let uid = self.loaded.entities[i].uid;
                let lead = crate::state::Leading { name: self.display_name(i), block: self.who_block(Who::Npc(uid))?, effects: self.loaded.entities[i].effects.clone() };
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
                e.active && e.companion.as_ref().is_some_and(|c| c.down.is_none())
            })
            .map(|i| (self.loaded.entities[i].uid, self.display_name(i), self.loaded.entities[i].body.pos))
            .collect()
    }

    /// The companions on the map who can act, with their stat blocks (group checks).
    pub(super) fn party_blocks(&self) -> Vec<(String, crate::srd::StatBlock)> {
        self.party_members().into_iter().filter_map(|(uid, name, _)| Some((name, self.who_block(Who::Npc(uid))?))).collect()
    }

    /// A group check (*Group check*): the hero and every companion on the map who can act.
    pub(super) fn group_check(&mut self, what: &str, dc: i32) -> bool {
        let others = self.party_blocks();
        self.world.group_check(what, dc, &others)
    }

    /// A contest (*Contest*) against the character `target` on this map (false without it).
    pub(super) fn contest(&mut self, what: &str, target: &str, against: &str, owner: Option<u32>) -> bool {
        let Some(i) = self.entity_index(target, owner) else {
            eprintln!("[events] Contest: no character '{target}' on this map");
            return false;
        };
        let (uid, name) = (self.loaded.entities[i].uid, self.display_name(i));
        let Some(block) = self.who_block(Who::Npc(uid)) else { return false };
        self.world.contest(what, &name, &block, against)
    }

    /// Search (the action bar): the hero rolls Perception (dim light, darkness and help apply), a
    /// minute passes, and the *Searched* triggers of the zones they stand in and of the props and
    /// characters within 2 tiles fire (*Search found* compares the roll). "You find nothing."
    /// when none of them runs.
    pub(super) fn search(&mut self) {
        if self.fight.is_some() {
            self.ui.toast(crate::lang::tr_ui("In a fight: use the action bar").into_owned());
            return;
        }
        if self.runner.busy() {
            return;
        }
        let total = self.world.lead_roll_check("perception").map_or(0, |r| r.total);
        self.world.last_search = Some(total);
        self.world.advance_hours(1.0 / 60.0);
        let ts = self.ts();
        let mut zones: Vec<u32> = self.zones_inside.iter().copied().collect();
        zones.sort();
        let near: Vec<u32> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.active && matches!(e.kind, crate::entity::EntityKind::Prop | crate::entity::EntityKind::Character) && e.companion.is_none() && e.body.pos.distance(self.player.pos) <= SEARCH_TILES * ts)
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
        self.world.last_search.map_or("-".into(), |t| t.to_string())
    }

    /// `senses=` for status: the light at the hero for sight checks (`light:dim`, `:darkvision`)
    /// and who helps with what (`help:athletics=Finn,…`).
    pub(super) fn senses_status(&self) -> String {
        let t = &self.world.training;
        let dv = if self.darkvision_ft() > 0 { ":darkvision" } else { "" };
        let help: Vec<String> = t.help.iter().map(|(k, v)| format!("{k}={v}")).collect();
        // (The hero's special senses: spells, items.)
        let see: Vec<String> = crate::srd::conditions::Sense::ALL
            .into_iter()
            .filter(|s| *s != crate::srd::conditions::Sense::Darkvision)
            .filter_map(|s| match self.sense_of(super::turns::Who::Player, s) {
                0 => None,
                u32::MAX => Some(s.id().replace(' ', "_")),
                f => Some(format!("{}{f}", s.id().replace(' ', "_"))),
            })
            .collect();
        format!("light:{}{dv} help:{}{}", t.sight.word(), if help.is_empty() { "-".into() } else { help.join(",") }, if see.is_empty() { String::new() } else { format!(" see:{}", see.join(",")) })
    }
}
