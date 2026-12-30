//! The actions of the group *Entities and the world*: who and what stands on the maps, travelling, shops, the hour and the weather.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_world(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        let ts = self.ts();
        match action {
            Action::Teleport { map, spawn } => {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(map, Arrival::Spawn(spawn.clone()));
                Step::Block
            }
            Action::CompanionOrder { target, order } => {
                self.order_companion(target, order, ctx.owner);
                Step::Continue
            }
            Action::RushTo { target, to } => {
                match (self.emote_target(target, ctx.owner), self.emote_target(to, ctx.owner)) {
                    (Some(who), Some(dest)) if !who.is_hero() => {
                        if let Some(i) = self.who_index(who) {
                            self.rush_to(i, dest);
                        }
                    }
                    (Some(_), Some(_)) => crate::say!(Events, "Rush to: the player can't be sent ('{target}')"),
                    _ => crate::say!(Events, "Rush to: no character '{target}' or '{to}'"),
                }
                Step::Continue
            }
            Action::ShopStock { target, item, op, count, price } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.change_stock(i, item, *op, *count, *price);
                }
                Step::Continue
            }
            Action::OpenCompanion { target } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.loaded.entities[i].companion.is_some()) {
                    Some(i) => self.windows.pending_companion = Some(self.loaded.entities[i].uid),
                    None => crate::say!(Events, "Open companion window: '{target}' is no companion here"),
                }
                Step::Continue
            }
            Action::SetLocked { target, locked } => {
                let Some(i) = self.entity_index(target, ctx.owner) else { return Step::Continue };
                if *locked {
                    if !self.loaded.entities[i].prop.unlocked {
                        return Step::Continue;
                    }
                    self.apply_lock(i);
                    // (A broken one that is locked again is whole.)
                    if self.object_broken(i) {
                        self.whole_again(i);
                    }
                    let uid = self.loaded.entities[i].uid;
                    return Step::Insert(self.collect(&GameEvent::Lock, &Source::Entity(uid)));
                }
                let Some(lock) = self.active_lock(i) else { return Step::Continue };
                if self.is_door(i) {
                    // (An unlocked door stays shut until someone opens it.)
                    self.loaded.entities[i].prop.unlocked = true;
                    self.persist(i);
                } else {
                    self.apply_unlock(i, &lock.on_unlock);
                }
                let uid = self.loaded.entities[i].uid;
                // Unlock triggers run before the rest of this sequence.
                Step::Insert(self.collect(&GameEvent::Unlock, &Source::Entity(uid)))
            }
            Action::SetActive { target, active } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    let e = &mut self.loaded.entities[i];
                    e.active = *active;
                    e.hidden = !*active;
                    e.away = false;
                    // Shown, a character with a daily routine goes where the hour wants it
                    // (another map's stop keeps it out of sight here).
                    if *active && e.routine.schedule.as_ref().is_some_and(|s| s.on) {
                        self.place_on_schedule(i);
                    }
                    self.persist(i);
                }
                Step::Continue
            }
            Action::SetState { target, state } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.set_prop_state(i, state);
                    // (A broken door shut by an event is a door again, whole.)
                    if self.object_broken(i) && !self.looks_broken(i) {
                        self.whole_again(i);
                    }
                }
                Step::Continue
            }
            Action::Patrol { target, active, points } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.loaded.entities[i].kind == EntityKind::Character => self.set_patrol(i, *active, points),
                    _ => crate::say!(Events, "Patrol: '{target}' is not a character on this map"),
                }
                Step::Continue
            }
            Action::Companion { target, join } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if *join => self.recruit(i),
                    Some(i) => self.dismiss(i, false),
                    // (0.44: one who waits elsewhere, a member the player made, or one placed on another map comes.)
                    None if *join && self.join_anywhere(target) => {}
                    None => crate::say!(Events, "Companion: '{target}' is not a character on this map"),
                }
                Step::Continue
            }
            Action::Schedule { target, active } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.loaded.entities[i].routine.schedule.is_some() => self.set_schedule(i, *active),
                    _ => crate::say!(Events, "Schedule: '{target}' is not a character with a schedule on this map"),
                }
                Step::Continue
            }
            Action::SetTime { hour } => {
                self.world.clock.hour = hour.rem_euclid(24.0);
                Step::Continue
            }
            Action::PassTime { hours } => {
                // (A number no clock can take, of a script's division by zero, would spoil it.)
                if hours.is_finite() && *hours >= 0.0 {
                    self.advance_time(*hours);
                } else {
                    crate::say!(Events, "Let time pass: {hours} hours can't go by");
                }
                Step::Continue
            }
            Action::PickPocket { target } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) => {
                        if let Err(why) = self.pick_pocket(i) {
                            self.ui.toast(crate::lang::tr_ui(why).into_owned());
                        }
                    }
                    None => crate::say!(Events, "Pick a pocket: no character '{target}' on this map"),
                }
                Step::Continue
            }
            Action::TurnHostile { target, hostile } => {
                match self.character_index(target, ctx.owner) {
                    Some(i) => self.turn_hostile(i, *hostile),
                    None => crate::say!(Events, "Turn hostile: no character '{target}' on this map"),
                }
                Step::Continue
            }
            Action::SendHome { target, map, spot, until, heal, calm } => {
                self.send_home(target, ctx.owner, (map, spot), *until, *heal, *calm);
                Step::Continue
            }
            Action::PlayerLight { radius, seconds, color, flicker } => {
                self.player_light_for(*radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::LightAt { x, y, radius, seconds, color, flicker } => {
                let ts = self.ts();
                self.light_at(vec2(*x, *y) * ts, *radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::Equip { target, item, slot } => {
                if let Some(why) = slot.and_then(|s| crate::hands::slot_refusal(&self.project.db, s, item)) {
                    crate::say!(Events, "Equip: {why}");
                } else if target == "player" {
                    if self.world.item_count(item) == 0 {
                        self.world.give_item(item, 1);
                    }
                    self.equip_item_to(who::Who::HERO, item, *slot);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.npc_equip_to(i, item, *slot);
                } else {
                    crate::say!(Events, "Equip: no character '{target}' on this map");
                }
                Step::Continue
            }
            Action::Unequip { target, slot } => {
                if target == "player" {
                    self.unequip(who::Who::HERO, *slot, None);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.npc_unequip(i, *slot);
                }
                Step::Continue
            }
            Action::GiveItemTo { target, item, count } | Action::TakeItemFrom { target, item, count } => {
                let give = matches!(action, Action::GiveItemTo { .. });
                if target == "player" {
                    if give {
                        self.world.give_item(item, *count);
                    } else {
                        self.world.take_item(item, *count);
                    }
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    // (A party member's bag holds what fits, as its other ways in: the rest falls at its feet; coins go
                    // into the party's purse.)
                    let who = self.loaded.entities[i].who();
                    if !give {
                        self.bag_remove(who, item, *count);
                    } else if self.sheet(who).is_some() {
                        let left = self.who_gets(who, item, *count);
                        if left > 0 {
                            self.say_bag_full(who);
                            let at = self.loaded.entities[i].body.pos;
                            self.place_drop(item, left, at);
                        }
                    } else {
                        self.bag_add(who, crate::inventory::ItemStack::new(item, *count));
                    }
                } else {
                    crate::say!(Events, "{}: no character '{target}' on this map", action.label());
                }
                Step::Continue
            }
            Action::Place { target, x, y } => {
                self.place(target, ctx, *x, *y);
                Step::Continue
            }
            Action::SetSpawners { map, zone, active } => {
                self.set_spawners(map, zone, *active);
                Step::Continue
            }
            Action::DefeatEnemies => {
                self.defeat_enemies();
                Step::Continue
            }
            Action::SetWeather { map, weather } => {
                let map = if map.is_empty() { self.loaded.map.name.clone() } else { map.clone() };
                match weather {
                    Some(w) => self.world.maps.weather.insert(map, crate::map::Weather::new(w.kind, w.intensity)),
                    None => self.world.maps.weather.remove(&map),
                };
                Step::Continue
            }
            Action::SetWind { map, wind } => {
                let map = if map.is_empty() { self.loaded.map.name.clone() } else { map.clone() };
                match wind {
                    Some(w) => self.world.maps.wind.insert(map, crate::map::Wind { toward: w.toward.rem_euclid(360.0), strength: w.strength.clamp(0.0, 1.0) }),
                    None => self.world.maps.wind.remove(&map),
                };
                Step::Continue
            }
            Action::OpenWorldMap { world, place, travel_to, by } => {
                self.open_world_map_action(world, place, travel_to, by);
                Step::Continue
            }
            Action::GiveVehicle { vehicle, world, place } => {
                self.give_vehicle_action(vehicle, world, place);
                Step::Continue
            }
            Action::TakeVehicle { vehicle } => {
                self.take_vehicle_action(vehicle);
                Step::Continue
            }
            Action::UseThing { target } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.loaded.entities[i].active) {
                    Some(i) => self.interact_entity(i),
                    None => crate::say!(Events, "Use a thing: no '{target}' on this map"),
                }
                Step::Continue
            }
            Action::ChangeShape { who, form, keep_hp } => {
                match self.entity_index(who, ctx.owner).filter(|&i| self.loaded.entities[i].kind == EntityKind::Character) {
                    Some(i) => self.change_shape(i, form, *keep_hp),
                    None => crate::say!(Events, "Change shape: no character '{who}' here"),
                }
                Step::Continue
            }
            Action::Lockpick { difficulty, var } => {
                let picked = self.pick_check(*difficulty).is_some_and(|r| r.success == Some(true));
                if !var.trim().is_empty() {
                    self.world.set_var(var, picked as i64);
                }
                Step::Continue
            }
            Action::OpenCrafting { station, title } => {
                self.open_crafting(station, title, ctx.owner);
                Step::Continue
            }
            Action::OpenShop { target } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.try_open_shop(i, false) => {}
                    _ => crate::say!(Events, "Open shop: '{target}' is not a merchant on this map"),
                }
                Step::Continue
            }
            Action::Move { target, dx, dy } => {
                let delta = vec2(*dx as f32, *dy as f32) * ts;
                if target == "player" {
                    self.player_mut().move_target = Some(self.player().pos + delta);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    let b = &mut self.loaded.entities[i].body;
                    b.move_target = Some(b.pos + delta);
                }
                Step::Block
            }
            Action::Face { target, facing } => {
                if target == "player" {
                    self.player_mut().facing = *facing;
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.loaded.entities[i].body.facing = *facing;
                }
                Step::Continue
            }
            _ => not_here(action),
        }
    }
}
