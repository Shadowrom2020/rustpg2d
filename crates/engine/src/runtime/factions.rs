//! Factions at runtime: the player's faction and standings, which characters are hostile to the
//! player (`RtEntity::hostile`: the definition's *Hostile*, or a faction the player's standing is
//! hostile with) and which characters are each other's foes (hostile factions). A kill by the party costs standing
//! with the victim's faction, more when one of it saw who did it (`ProjectConfig::kill_standing`, `kill_standing_seen`), unless the
//! faction's kills don't matter (`Faction::kills_dont_matter`).

use super::who::Who;
use super::Game;
use crate::srd::conditions::{self, Condition};

/// How near (tiles) a character of the victim's faction has to be to witness a kill.
const WITNESS_TILES: f32 = 12.0;

/// An attack made hidden or invisible: the blow gives the attacker away before it lands, but who didn't see it coming
/// saw no killer.
pub(super) struct UnseenBlow {
    by: Who,
    target: Who,
    /// Who saw the attacker all the same (blindsight, truesight): uids.
    seen_by: Vec<u32>,
}

impl Game {
    /// Does `f` as `by`'s doing: a death it brings counts for them ([`Game::kill_costs_standing`]). None: whose doing it
    /// was already (the damage a spell's fall deals is the caster's).
    pub(super) fn blamed<T>(&mut self, by: Option<Who>, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.resolving.killer;
        self.resolving.killer = by.or(outer);
        let out = f(self);
        self.resolving.killer = outer;
        out
    }

    /// Who gave `who` the damage of type `t` that comes every round (a burn, a poison); None: nobody known.
    pub(super) fn ongoing_giver(&self, who: Who, t: crate::srd::DamageType) -> Option<Who> {
        let given = self.who_conditions(who).iter().filter(|a| !a.on_source_turn && a.ongoing.as_ref().is_some_and(|o| o.damage_type == Some(t)));
        given.filter_map(|a| self.who_of_tag(if a.by.is_empty() { conditions::caster_tag(&a.source)? } else { &a.by })).next()
    }

    /// Before `who`'s attack on `target` gives it away: hidden or invisible, who sees it now is remembered for the kill.
    pub(super) fn note_unseen_blow(&mut self, who: Who, target: Who) {
        let hidden = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.hidden);
        let unseen = hidden || conditions::has(self.who_conditions(who), Condition::Invisible);
        self.combat.unseen_blow = unseen.then(|| {
            let seen_by = (0..self.loaded.entities.len()).filter(|&i| self.sees_killer(i, who)).map(|i| self.loaded.entities[i].uid).collect();
            UnseenBlow { by: who, target, seen_by }
        });
    }

    /// Character `i` sees `killer` now: not blind, a clear line, no darkness or fog between them that hides it, and it is
    /// neither hidden from `i` nor sneaking unnoticed.
    fn sees_killer(&self, i: usize, killer: Who) -> bool {
        let e = &self.loaded.entities[i];
        let me = e.who();
        if !e.active || e.kind != crate::entity::EntityKind::Character || me == killer {
            return false;
        }
        let hidden = match &self.fight {
            Some(c) => c.fighter(killer).is_some_and(|f| f.hidden) && !self.perceives(me, killer),
            None => self.sneaking() && self.in_party(killer) && !self.notices_one(i, WITNESS_TILES, killer),
        };
        !hidden && self.can_see(me, killer) && self.clear_between(me, killer)
    }

    /// No wall or tall prop stands between two creatures.
    fn clear_between(&self, a: Who, b: Who) -> bool {
        let middle = |w: Who| self.who_pos(w) - gfx::prelude::vec2(0.0, self.body(w).map_or(0.0, |b| b.hitbox.y / 2.0));
        self.line_clear(middle(a), middle(b))
    }

    /// Someone of `faction` saw `killer` kill character `i`: another living, conscious character of it (none of the
    /// party) within [`WITNESS_TILES`] of the victim, with both in sight.
    fn kill_witnessed(&self, i: usize, faction: &str, killer: Who) -> bool {
        let victim = self.loaded.entities[i].who();
        let unseen = self.combat.unseen_blow.as_ref().filter(|b| b.by == killer && b.target == victim);
        (0..self.loaded.entities.len()).any(|k| {
            let e = &self.loaded.entities[k];
            let near = k != i && e.active && e.kind == crate::entity::EntityKind::Character && e.body.pos.distance(self.loaded.entities[i].body.pos) <= WITNESS_TILES * self.ts();
            if !near || e.companion.is_some() || e.lying.knocked_out || e.lying.corpse.is_some() || self.faction_id(e) != faction {
                return false;
            }
            // (A bystander has no hit points to be out of.)
            let list = self.effects_of(e);
            let out = (e.max_hp > 0 && self.hp_of(e) <= 0) || conditions::has(list, Condition::Unconscious) || conditions::has(list, Condition::Petrified) || self.npc_pose(k) == "lie";
            !out && self.can_see(e.who(), victim) && self.clear_between(e.who(), victim) && unseen.map_or_else(|| self.sees_killer(k, killer), |b| b.seen_by.contains(&e.uid))
        })
    }

    /// Character `i` was killed: when it was the party's doing, the standing with its faction falls, by more when one of
    /// the faction saw it. Nothing is lost or said for a faction whose kills don't matter, or at the lowest standing already.
    pub(super) fn kill_costs_standing(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        let felled = self.fight.as_ref().and_then(|c| c.fighter(e.who())).and_then(|f| f.mon.felled_by);
        let Some(killer) = self.resolving.killer.or(felled).filter(|w| self.in_party(*w)) else { return };
        let id = self.faction_id(e);
        if e.kind != crate::entity::EntityKind::Character || self.project.config.factions.get(&id).is_none_or(|f| f.kills_dont_matter) {
            return;
        }
        let before = self.standing(&id);
        if before <= -100 {
            return;
        }
        let config = &self.project.config;
        let loss = if self.kill_witnessed(i, &id, killer) { config.kill_standing_seen } else { config.kill_standing };
        if loss == 0 {
            return;
        }
        self.change_standing(&id, -(loss.min(200) as i32));
        let name = self.project.config.factions.get(&id).map_or(id.clone(), |f| crate::lang::tr(&f.name));
        let line = crate::lang::tr_ui("Standing with {}: {}").replacen("{}", &name, 1).replacen("{}", &format!("{:+}", self.standing(&id) - before), 1);
        // (The last foe's death ends the fight, and its log goes with it: a message then, as outside a fight.)
        if !self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| f.side == super::turns::Side::Enemy && !f.out)) {
            self.ui.toast(line.clone());
        }
        self.fight_log(line);
    }

    /// The player's faction: the one they joined (*Set faction*), else their race's (a race
    /// without one: none), else the player character's ("" = none).
    pub(super) fn player_faction(&self) -> String {
        if !self.world.person.faction.is_empty() {
            return self.world.person.faction.clone();
        }
        match self.player_race() {
            Some(r) => r.faction.clone(),
            None => self.project.db.faction_of(&self.project.config.player),
        }
    }

    /// A character's faction id: what *Set faction* gave it, else the placed character's own,
    /// else its definition's or race's ("" = none).
    pub(super) fn faction_id(&self, e: &super::RtEntity) -> String {
        match &e.person.faction_set {
            Some(f) => f.clone(),
            None if !e.person.faction_placed.is_empty() => e.person.faction_placed.clone(),
            None => self.project.db.faction_of(&e.def),
        }
    }

    /// Puts a character into the faction [`faction_id`](Self::faction_id) says: its index, and
    /// whether it attacks the player.
    pub(super) fn apply_faction(&self, e: &mut super::RtEntity) {
        let (index, hostile) = self.faction_effect(e);
        e.faction = index;
        if e.companion.is_none() && !e.lying.knocked_out {
            e.hostile = hostile;
        }
    }

    /// A character's faction index and whether it attacks the player.
    fn faction_effect(&self, e: &super::RtEntity) -> (Option<u16>, bool) {
        let id = self.faction_id(e);
        (self.factions.index(&id), (self.hostile_to_player(&e.def, &id) || self.turned(e)) && !self.takes_for_another(e))
    }

    /// *Set faction*: `target` ("player", "self" or a name on this map) joins `faction`; "" = back
    /// to its own.
    pub(super) fn set_faction(&mut self, target: &str, faction: &str, owner: Option<u32>) {
        if !faction.is_empty() && self.project.config.factions.get(faction).is_none() {
            crate::say!(Events, "Set faction: no faction '{faction}' among the project's factions (the World page)");
        }
        if target == "player" {
            self.world.person.faction = faction.to_string();
            self.refresh_hostility();
            return;
        }
        let Some(i) = self.entity_index(target, owner).filter(|&i| self.loaded.entities[i].kind == crate::entity::EntityKind::Character) else {
            crate::say!(Events, "Set faction: '{target}' is not a character on this map");
            return;
        };
        self.loaded.entities[i].person.faction_set = (!faction.is_empty()).then(|| faction.to_string());
        let (index, hostile) = self.faction_effect(&self.loaded.entities[i]);
        let hunts_party = self.loaded.entities[i].ai.target.is_some_and(|w| self.in_party(w));
        let e = &mut self.loaded.entities[i];
        e.faction = index;
        if e.companion.is_none() && !e.lying.knocked_out {
            // Calmed down: it stops hunting the player.
            if e.hostile && !hostile && hunts_party {
                e.ai = Default::default();
            }
            e.hostile = hostile;
        }
        self.persist(i);
    }

    /// The player's standing with a faction.
    pub(super) fn standing(&self, faction: &str) -> i32 {
        self.world.story.standing.get(faction).copied().unwrap_or_else(|| self.project.config.factions.base_standing(&self.player_faction(), faction))
    }

    /// Characters of this definition attack the player: their faction's standing is at
    /// [`HOSTILE_AT`](crate::factions::HOSTILE_AT) or below, or they are *Hostile* and the player
    /// isn't a friend of their faction (no faction: *Hostile* alone decides).
    pub(super) fn hostile_to_player(&self, def: &str, faction: &str) -> bool {
        let marked = self.project.db.character(def).is_some_and(|d| d.hostile);
        let known = !faction.is_empty() && self.project.config.factions.get(faction).is_some();
        crate::factions::attacks_player(marked, known.then(|| self.standing(faction)))
    }

    /// Whether `e` takes the disguised hero for somebody else (`Buff::Disguised`): one who isn't *Hostile* to everybody, and whose passive
    /// Investigation doesn't see through it.
    fn takes_for_another(&self, e: &super::RtEntity) -> bool {
        let dc = crate::srd::conditions::buffs(&self.world.hero.effects).filter_map(|b| if let crate::srd::conditions::Buff::Disguised { dc } = b { Some(*dc) } else { None }).max();
        dc.is_some_and(|dc| !self.project.db.character(&e.def).is_some_and(|d| d.hostile) && 10 + self.check_bonus(e.who(), "investigation") as i32 <= dc)
    }

    /// Once a frame outside fights: whoever the hero's disguise fools is told apart anew when it is put on or falls.
    pub(super) fn refresh_disguise(&mut self) {
        let on = crate::srd::conditions::buffs(&self.world.hero.effects).any(|b| matches!(b, crate::srd::conditions::Buff::Disguised { .. }));
        if on != self.moves.disguised && self.fight.is_none() {
            self.moves.disguised = on;
            self.refresh_hostility();
        }
    }

    /// Recomputes who is hostile to the player (after a standing or the player's race changed).
    pub(super) fn refresh_hostility(&mut self) {
        let mut roused = Vec::new();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if e.kind != crate::entity::EntityKind::Character || e.companion.is_some() || e.lying.knocked_out {
                continue;
            }
            let hostile = (self.hostile_to_player(&e.def, &self.faction_id(e)) || self.turned(e)) && !self.takes_for_another(e);
            if hostile && !e.hostile && e.active {
                roused.push(i);
            }
            let hunts_party = e.ai.target.is_some_and(|w| self.in_party(w));
            let e = &mut self.loaded.entities[i];
            if e.hostile && !hostile {
                // Calmed down: it stops hunting the player.
                if hunts_party {
                    e.ai = Default::default();
                }
            }
            e.hostile = hostile;
        }
        for i in roused {
            self.roused(i);
        }
    }

    /// Changes the player's standing with a faction (clamped to -100..100).
    pub(super) fn change_standing(&mut self, faction: &str, by: i32) {
        if faction.is_empty() {
            return;
        }
        let now = (self.standing(faction) + by).clamp(-100, 100);
        self.world.story.standing.insert(faction.to_string(), now);
        self.refresh_hostility();
    }

    /// Characters `i` and `j` belong to factions hostile to each other.
    pub(super) fn foes(&self, i: usize, j: usize) -> bool {
        self.factions.hostile(self.loaded.entities[i].faction, self.loaded.entities[j].faction)
    }

    /// `factions=` for `status`: the player's faction and the standings with every faction.
    pub(super) fn factions_status(&self) -> String {
        if self.project.config.factions.is_empty() {
            return "-".into();
        }
        let list: Vec<String> = self.project.config.factions.list.iter().map(|f| format!("{}:{}", f.id, self.standing(&f.id))).collect();
        // Characters whose faction isn't their definition's (placed so, or changed in play).
        let own: Vec<String> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.kind == crate::entity::EntityKind::Character && (e.person.faction_set.is_some() || !e.person.faction_placed.is_empty()))
            .map(|e| format!("{}={}{}", if e.name.is_empty() { format!("#{}", e.uid) } else { e.name.clone() }, self.faction_id(e), if e.person.faction_set.is_some() { "*" } else { "" }))
            .collect();
        let own = if own.is_empty() { String::new() } else { format!("{{{}}}", own.join(" ")) };
        format!("{}[{}]{own}", self.player_faction(), list.join(" "))
    }
}
