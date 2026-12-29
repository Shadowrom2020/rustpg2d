//! Firing events: whose they are ([`Source`]), the triggers that answer collected ([`Game::collect`]) and their actions queued
//! ([`Game::fire`]); the hours the clock passed; an editor's *Try it* ([`Game::raise`], [`Game::raise_one`]).

use super::*;

/// The events under way: the running one's queue, those beside it, and what waits to fire.
#[derive(Default)]
pub(super) struct Events {
    /// The running event's queue: what it still has to do.
    pub(super) runner: crate::events::runner::ActionRunner,
    /// The parallel common events running now (their own queues; not saved).
    pub(super) common: std::collections::BTreeMap<String, crate::events::runner::ActionRunner>,
    /// *Run alongside*: queues started by events and cut-scene cues that run beside the main one
    /// until they are done (not saved).
    pub(super) side: Vec<crate::events::runner::ActionRunner>,
    /// The running event's actions are being done now (or those running alongside it): a move route begun is the scene's.
    pub(super) scene_acts: bool,
    /// What happened and has not been given to its triggers yet, and where.
    pub(super) pending: Vec<(crate::events::GameEvent, Source)>,
    /// The zones the one who is walked stands in (*Enter* and *Leave* fire when that changes).
    pub(super) zones_inside: std::collections::HashSet<u32>,
    /// It was put somewhere without walking since they were looked at ([`Game::put_down`]), and the zones there.
    pub(super) put_in: Option<std::collections::HashSet<u32>>,
    /// The zones entered (true) and left (false) since it last walked by itself: an event that puts it back into its own zone
    /// doesn't run for ever.
    pub(super) passed: std::collections::HashSet<(u32, bool)>,
    /// Running move routes (not saved: they end with the map).
    pub(super) routes: Vec<super::routes::RouteRun>,
    /// A cut-scene asset to start from a moment (`--cutscene ID --cutscene-at SECS`): id, seconds.
    pub(super) cutscene_from: Option<(String, f32)>,
}

/// Callback collecting `(once-key, triggers, owner)` while gathering event handlers.
type TriggerSink<'a> = dyn FnMut(String, &[Trigger], Option<u32>) + 'a;

/// Whose event an editor raises ([`Game::raise`]): the map being played, or a thing or a zone
/// on it by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventOwner {
    Map,
    Entity(u32),
    Zone(u32),
}

/// One event of an owner by its place in its list, from 0 ([`Game::raise_one`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventAt {
    /// The owner's own events: those of a placed character, prop or item, of a zone, of the map.
    Own(usize),
    /// The events of a placed thing's definition.
    Definition(usize),
}

/// Which owner's triggers an event is delivered to.
#[derive(Clone, Debug)]
pub(super) enum Source {
    Entity(u32),
    Zone(u32),
    Map,
    Item(String),
    /// Custom events: map, all zones and all active entities.
    Broadcast,
}

impl Game {
    pub(super) fn zones_at(&self, p: Vec2) -> HashSet<u32> {
        let ts = self.ts();
        self.loaded
            .map
            .zones
            .iter()
            .filter(|z| z.contains(p, ts))
            .map(|z| z.uid)
            .collect()
    }

    /// The one walked was put where it stands without walking (a teleport, a fall's landing, a climb out of a chasm): the
    /// zones there are entered and those it was in left at the next [`Game::zones_changed`], once nothing holds the game;
    /// what leads on there (a portal, a drop, a way out) doesn't take it.
    pub(super) fn put_down(&mut self) {
        self.events.put_in = Some(self.zones_at(self.walked_body().pos));
    }

    /// Whether a teleport led into or out of zones that don't know it yet ([`Game::put_down`]).
    pub(super) fn zones_waiting(&self) -> bool {
        self.events.put_in.is_some() && self.zones_at(self.walked_body().pos) != self.events.zones_inside
    }

    /// The zones the one walked stands in now against those it stood in: *Leave* and *Enter* fire, a trap springs and,
    /// with `leads_on`, a drop, a portal or a way out takes it (`running`: a jump's run-up). Walking and being put somewhere
    /// ([`Game::put_down`]) count alike. Events that put it from zone to zone end: until it is its own master again
    /// (a call without a `put_down` before it) each zone is entered and left once. True = it left the spot.
    pub(super) fn zones_changed(&mut self, running: bool, leads_on: bool) -> bool {
        let put_in = self.events.put_in.take();
        if put_in.is_none() {
            self.events.passed.clear();
        }
        let put_in = put_in.unwrap_or_default();
        let now = self.zones_at(self.walked_body().pos);
        let entered: Vec<u32> = now.difference(&self.events.zones_inside).copied().collect();
        let left: Vec<u32> = self.events.zones_inside.difference(&now).copied().collect();
        self.events.zones_inside = now;
        for uid in left {
            if self.events.passed.insert((uid, false)) {
                self.fire(GameEvent::Leave, Source::Zone(uid));
            }
        }
        for uid in entered {
            if !self.events.passed.insert((uid, true)) {
                continue;
            }
            self.fire(GameEvent::Enter, Source::Zone(uid));
            // A trap there springs (found or not) unless disarmed.
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Trap { .. })) {
                self.enter_trap_zone(uid);
            }
            // (What leads on, below, takes who walks in; who was put down in it stays there.)
            if !leads_on || put_in.contains(&uid) {
                continue;
            }
            // A pit or a ledge: a jump over it, or a fall (the one walked: a member walked alone too).
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Drop { .. })) && self.enter_drop(uid, running) {
                return true;
            }
            let portal = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::Portal { target_map, target_spawn, by_door: false } => Some((target_map.clone(), Arrival::Spawn(target_spawn.clone()))),
                ZoneKind::Transition { target_map, target_zone } if !target_map.is_empty() => Some((target_map.clone(), Arrival::Beside(target_zone.clone()))),
                _ => None,
            });
            if let Some((map, arrival)) = portal {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(&map, arrival);
                return true;
            }
            // A way out to a world map: its travel screen.
            let exit = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::WorldExit { world, place } => Some((world.clone(), place.clone())),
                _ => None,
            });
            if let Some((world, place)) = exit {
                // (On an encounter's battle map it is the way on, or a flight: `roadside.rs`.)
                // (That fight over or fled from, the journey itself goes on: a battle map's exit names no world of its own.)
                let on_the_road = world.is_empty() && self.world.travel.journey.is_some();
                if self.road_exit_entered() || (!on_the_road && self.open_travel(&world, &place, Some(uid))) {
                    return true;
                }
            }
        }
        false
    }

    /// Collects actions of all triggers reacting to `ev` from `source`.
    pub(super) fn collect(&mut self, ev: &GameEvent, source: &Source) -> Vec<(Action, ActionCtx)> {
        self.collect_only(ev, source, None)
    }

    /// [`Game::collect`]; with `only`, of that one trigger of the source alone.
    fn collect_only(&mut self, ev: &GameEvent, source: &Source, only: Option<EventAt>) -> Vec<(Action, ActionCtx)> {
        let map = &self.loaded.map;
        let mut candidates: Vec<(String, Trigger, Option<u32>)> = Vec::new();
        let mut add = |key: String, triggers: &[Trigger], owner: Option<u32>| {
            // (A definition's triggers are those whose once-key names it: `…/def:…`.)
            let def = key.contains("/def:");
            for (i, t) in triggers.iter().enumerate() {
                let at = if def { EventAt::Definition(i) } else { EventAt::Own(i) };
                if t.on.matches(ev) && only.is_none_or(|o| o == at) {
                    candidates.push((format!("{key}/{i}"), t.clone(), owner));
                }
            }
        };
        let db = &self.project.db;
        let rt = &self.loaded.entities;
        let add_entity = |uid: u32, add: &mut TriggerSink| {
            if let Some(e) = rt.iter().find(|e| e.uid == uid) {
                // The once-key names something that lasts (saves keep it): companions and visitors
                // by where they are placed, spawned characters by their spawner and definition
                // (every spawn has a new runtime uid), placed entities by their uid.
                let key = if let Some(l) = &e.companion {
                    format!("{}/def:{}", l.map, l.uid)
                } else if let Some(v) = &e.routine.visitor {
                    format!("{}/def:{}", v.map, v.uid)
                } else if let Some(z) = e.spawned_by {
                    format!("{}/spawn:{}/def:{}", map.name, z, e.def)
                } else if let Some(of) = e.lying.corpse {
                    // A corpse: the placed character it was, else (spawned) its definition's on the map.
                    if map.entities.iter().any(|p| p.uid == of) {
                        format!("{}/def:{}", map.name, of)
                    } else {
                        format!("{}/corpse/def:{}", map.name, e.def)
                    }
                } else {
                    format!("{}/def:{}", map.name, e.uid)
                };
                add(key, db.def_triggers(e.kind, &e.def), Some(uid));
            }
            // (A corpse has the triggers of the placed character it was.)
            let placed = rt.iter().find(|e| e.uid == uid).and_then(|e| e.lying.corpse).unwrap_or(uid);
            if let Some(e) = map.entities.iter().find(|e| e.uid == placed) {
                add(format!("{}/e:{}", map.name, e.uid), &e.triggers, Some(uid));
            }
            // A companion's own triggers come along from where it is placed; so do a visitor's (one that is both for a
            // moment, a member just gone home to another map, has them once: its *Left the party* ran twice).
            if let Some(l) = rt.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()) {
                add(format!("{}/e:{}", l.map, l.uid), &l.triggers, Some(uid));
            } else if let Some(v) = rt.iter().find(|e| e.uid == uid).and_then(|e| e.routine.visitor.as_ref()) {
                add(format!("{}/e:{}", v.map, v.uid), &v.triggers, Some(uid));
            }
        };
        match source {
            Source::Entity(uid) => add_entity(*uid, &mut add),
            Source::Zone(uid) => {
                if let Some(z) = map.zones.iter().find(|z| z.uid == *uid) {
                    add(format!("{}/z:{}", map.name, z.uid), &z.triggers, None);
                }
            }
            Source::Map => add(format!("{}/map", map.name), &map.triggers, None),
            Source::Item(id) => {
                if let Some(d) = db.item(id) {
                    add(format!("item:{id}"), &d.on_use, None);
                }
            }
            Source::Broadcast => {
                add(format!("{}/map", map.name), &map.triggers, None);
                for z in &map.zones {
                    add(format!("{}/z:{}", map.name, z.uid), &z.triggers, None);
                }
                let active: Vec<u32> =
                    self.loaded.entities.iter().filter(|e| e.active).map(|e| e.uid).collect();
                for uid in active {
                    add_entity(uid, &mut add);
                }
            }
        }

        let mut out = Vec::new();
        let subject = self.event_subject(ev);
        for (key, trigger, owner) in candidates {
            if trigger.once && self.world.story.fired.contains(&key) {
                continue;
            }
            let item = match ev {
                GameEvent::UseItem { item } => item.clone(),
                _ => String::new(),
            };
            let mut ctx = ActionCtx { owner, item, subject, event: 0 };
            if !conditions_met(self, &trigger.conditions, &ctx) {
                continue;
            }
            if !trigger.actions.is_empty() {
                ctx.event = self.recorded(owner, |g| {
                    let (whose, at) = g.trigger_place(&key, owner);
                    let (EventAt::Own(at) | EventAt::Definition(at)) = at;
                    record::Cause::Trigger { on: trigger.on.clone(), whose, at }
                });
            }
            if trigger.once {
                self.world.story.fired.insert(key);
            }
            out.extend(trigger.actions.into_iter().map(|a| (a, ctx.clone())));
        }
        out
    }

    /// Fires the map's *Time reached* triggers whose hour the clock passed since the last
    /// frame (by running, sleeping or Set time); a jump back in time fires nothing.
    pub(super) fn check_clock(&mut self) {
        let now = self.world.clock.day as f64 * 24.0 + self.world.clock.hour as f64;
        let Some(prev) = self.seen.clock.replace(now) else { return };
        let hour = |t: &crate::events::TriggerOn| matches!(t, crate::events::TriggerOn::Hour { .. });
        let characters: Vec<u32> = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.listens(i, hour)).map(|i| self.loaded.entities[i].uid).collect();
        if now <= prev || now - prev >= 24.0 || (characters.is_empty() && !self.loaded.map.triggers.iter().any(|t| hour(&t.on))) {
            return;
        }
        let ev = GameEvent::Hour { from: prev.rem_euclid(24.0) as f32, to: self.world.clock.hour };
        self.fire(ev.clone(), Source::Map);
        // (And the characters' own: a lycanthrope at dusk.)
        for uid in characters {
            self.fire(ev.clone(), Source::Entity(uid));
        }
    }

    /// Whether entity `i` has a trigger (its definition's or its own placed one's) on an event
    /// `on` matches.
    pub(super) fn listens(&self, i: usize, on: impl Fn(&crate::events::TriggerOn) -> bool) -> bool {
        let e = &self.loaded.entities[i];
        let placed = self.loaded.placed(e.uid).map_or(&[][..], |p| p.triggers.as_slice());
        // (A visitor's, or one who waits here: its placement's, which came along.)
        let visiting = e.routine.visitor.as_ref().map_or(&[][..], |v| v.triggers.as_slice());
        self.project.db.def_triggers(e.kind, &e.def).iter().chain(placed).chain(visiting).any(|t| on(&t.on))
    }

    /// Raises the event a trigger waits for as if it had just happened to `owner` (an editor's
    /// *Try it*): every trigger of the owner that waits for it runs, when its conditions hold.
    /// False when none ran.
    pub fn raise(&mut self, on: &crate::events::TriggerOn, owner: EventOwner) -> bool {
        let _in = self.put_in_place();
        let source = match (owner, on) {
            // (A raised event reaches the map, its zones and everything on it.)
            (_, crate::events::TriggerOn::Custom { .. }) => Source::Broadcast,
            _ => Self::source_of(owner),
        };
        self.fire(Self::event_of(on), source)
    }

    /// Plays one event of `owner` as if what it waits for (`on`) had just happened (an editor's
    /// *Try it* on one event): its conditions are checked, an event that plays once is kept as
    /// played, its actions queue as a raised event's do; the owner's other events wait. False
    /// when it didn't run (its conditions don't hold, it played once already, it is no event of
    /// the owner waiting for `on`).
    pub fn raise_one(&mut self, on: &crate::events::TriggerOn, owner: EventOwner, at: EventAt) -> bool {
        let _in = self.put_in_place();
        self.fire_only(Self::event_of(on), Self::source_of(owner), Some(at))
    }

    /// Puts a stand-in of definition `def` (a character, a prop or an item) on a free tile beside
    /// the hero, in the running game alone (no map file or save game knows it): an editor's *Try
    /// it* for a definition placed nowhere, whose events are then raised for it with
    /// [`Game::raise_one`] and [`EventOwner::Entity`] of the uid returned. In front of the hero
    /// when that tile is free, else the nearest free one within 3 tiles; it faces the hero. None
    /// when there is no such definition or no free tile.
    pub fn add_stand_in(&mut self, kind: EntityKind, def: &str) -> Option<u32> {
        let _in = self.put_in_place();
        let db = &self.project.db;
        let known = match kind {
            EntityKind::Character => db.character(def).is_some(),
            EntityKind::Prop => db.prop(def).is_some(),
            EntityKind::Item => db.item(def).is_some(),
        };
        if !known {
            crate::say!(Game, "stand-in: no {} '{def}'", kind.label());
            return None;
        }
        let ts = self.ts();
        let hero = crate::grid::feet_tile(self.player().pos, ts);
        let free = |p: (i32, i32)| {
            p != hero && !self.tile_blocks_npc(p.0, p.1) && !self.prop_blocks(p.0, p.1) && !self.loaded.entities.iter().any(|e| e.active && !e.gone && crate::grid::feet_tile(e.body.pos, ts) == p)
        };
        let (fx, fy) = self.player().facing.dir();
        let front = (hero.0 + fx as i32, hero.1 + fy as i32);
        let ring = |r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))).filter(move |(dx, dy)| dx.abs().max(dy.abs()) == r);
        let tile = std::iter::once(front).chain((1..=3).flat_map(ring).map(|(dx, dy)| (hero.0 + dx, hero.1 + dy))).find(|p| free(*p))?;
        let facing = Facing::from_vec((hero.0 - tile.0) as f32, (hero.1 - tile.1) as f32).unwrap_or(Facing::Down);
        let uid = self.spawning.next_uid;
        self.spawning.next_uid += 1;
        let e = self.new_rt_entity(kind, def, uid, "", crate::grid::feet_spot(tile, ts), facing, true);
        self.loaded.entities.push(e);
        // (Pushed in by more than a tile: the occupancy grid learns of it now.)
        self.occupy(self.loaded.entities.len() - 1);
        Some(uid)
    }

    fn source_of(owner: EventOwner) -> Source {
        match owner {
            EventOwner::Map => Source::Map,
            EventOwner::Entity(uid) => Source::Entity(uid),
            EventOwner::Zone(uid) => Source::Zone(uid),
        }
    }

    /// The event a trigger waiting for `on` reacts to.
    fn event_of(on: &crate::events::TriggerOn) -> GameEvent {
        use crate::events::TriggerOn as T;
        match on {
            T::Interact => GameEvent::Interact,
            T::Enter => GameEvent::Enter,
            T::Leave => GameEvent::Leave,
            T::UseItem { item } => GameEvent::UseItem { item: item.clone() },
            T::MapEnter => GameEvent::MapEnter,
            T::Custom { name } => GameEvent::Custom { name: name.clone() },
            T::Defeat => GameEvent::Defeat,
            T::Unlock => GameEvent::Unlock,
            T::Lock => GameEvent::Lock,
            // (Just across the line the trigger watches.)
            T::HpBelow { percent } => GameEvent::HpBelow { from: 1.0, to: (*percent as f32 / 100.0 - 0.01).max(0.0) },
            T::Sleep => GameEvent::Sleep,
            T::Hour { hour } => GameEvent::Hour { from: hour.rem_euclid(24.0) - 0.01, to: hour.rem_euclid(24.0) },
            T::CombatStart => GameEvent::CombatStart,
            T::CombatEnd => GameEvent::CombatEnd,
            T::Search => GameEvent::Search,
            T::TrapSprung => GameEvent::TrapSprung,
            T::TrapDisarmed => GameEvent::TrapDisarmed,
            T::Looted => GameEvent::Looted,
            T::JoinedParty => GameEvent::JoinedParty,
            T::LeftParty => GameEvent::LeftParty,
            T::Fell => GameEvent::Fell,
            T::PocketPicked => GameEvent::PocketPicked,
            T::PocketNoticed => GameEvent::PocketNoticed,
            T::TurnsHostile => GameEvent::TurnsHostile,
            T::WouldHaveDied => GameEvent::WouldHaveDied,
        }
    }

    pub(super) fn fire(&mut self, ev: GameEvent, source: Source) -> bool {
        self.fire_only(ev, source, None)
    }

    /// [`Game::fire`]; with `only`, that one trigger of the source alone.
    fn fire_only(&mut self, ev: GameEvent, source: Source, only: Option<EventAt>) -> bool {
        // Entering a zone may be where a quest step leads.
        if let (GameEvent::Enter, Source::Zone(uid)) = (&ev, &source) {
            if let Some(name) = self.loaded.map.zones.iter().find(|z| z.uid == *uid).map(|z| z.name.clone()) {
                self.quest_reach(&name);
            }
        }
        let actions = self.collect_only(&ev, &source, only);
        let any = !actions.is_empty();
        for (a, ctx) in actions {
            self.events.runner.push(&[a], &ctx);
        }
        any
    }
}
