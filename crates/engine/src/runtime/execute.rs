//! The events' actions carried out: the game as the action runner's host ([`ActionHost`]).

use super::*;

impl ActionHost for Game {
    fn world(&mut self) -> &mut WorldState {
        &mut self.world
    }

    fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        // (A message of the action says whose event it is.)
        let _about = crate::say::about(ctx.owner.map(|uid| self.loaded.entities.iter().find(|e| e.uid == uid).map_or((uid, String::new()), RtEntity::said_as)));
        if self.on_title() && !action.plays_on_title() {
            crate::say!(Events, "{}: the title screen can't play this action; skipped", action.label());
            return Step::Continue;
        }
        let ts = self.ts();
        self.world.speaking.name = self.answerer(ctx);
        self.world.speaking.sex = ctx.member().and_then(|uid| self.member_sex(uid));
        match action {
            Action::Dialog { speaker: raw, text } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_dialog(&speaker, &text);
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::Choice { speaker: raw, text, options, var, .. } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                let options: Vec<String> = options.iter().map(|o| self.world.expand_text(o)).collect();
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_choice(&speaker, &text, &options, var);
                // (A party member answers: the box says so before the answers.)
                self.ui.set_answerer(&self.answerer(ctx));
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::Teleport { map, spawn } => {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(map, Arrival::Spawn(spawn.clone()));
                Step::Block
            }
            Action::PlaySound { sound, volume, pitch, pan } => {
                let plain = (*volume - 1.0).abs() < 0.001 && (*pitch - 1.0).abs() < 0.001 && pan.abs() < 0.001;
                // From the character or prop whose trigger plays it: its caption names the side.
                match ctx.owner.and_then(|u| self.loaded.entities.iter().find(|e| e.uid == u)).map(|e| e.body.pos) {
                    Some(at) if plain => self.sound_from(sound, at),
                    _ if plain => self.audio.play(sound),
                    _ => self.audio.play_with(sound, *volume, *pitch, *pan),
                }
                Step::Continue
            }
            Action::PlayMusic { sound, fade } => {
                self.set_peace_music_fade(sound, *fade);
                Step::Continue
            }
            Action::PlayMusicEffect { sound, wait } => {
                let secs = self.audio.play_music_effect(sound);
                if *wait && secs > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::Heal { amount } => {
                // (Whoever set the event off: a party member who talks to the healer is healed, 0.44.)
                match ctx.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => self.heal_entity(i, *amount),
                    None => self.heal(*amount),
                }
                Step::Continue
            }
            Action::HealCharacter { target, amount } => {
                self.heal_character(target, *amount, ctx.owner);
                Step::Continue
            }
            Action::CompanionOrder { target, order } => {
                self.order_companion(target, order, ctx.owner);
                Step::Continue
            }
            Action::ShowPicture { layer, texture: sheet, frame, anchor, on_map, x, y, scale, opacity, rotation, tint, blend } => {
                let look = crate::pictures::PictureLook { x: *x, y: *y, scale: *scale, opacity: *opacity, rotation: *rotation, tint: *tint };
                self.show_picture(*layer, sheet, *frame, *anchor, *on_map, *blend, look);
                Step::Continue
            }
            Action::MovePicture { layer, to, seconds, easing, wait } => {
                if self.move_picture(*layer, to, *seconds, *easing) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ErasePicture { layer } => {
                self.erase_picture(*layer);
                Step::Continue
            }
            Action::CallCommon { id } => Step::Insert(self.common_actions(id, ctx)),
            Action::Camera { aim, seconds, easing, zoom, wait } => {
                if self.start_camera(aim, ctx.owner, *seconds, *easing, *zoom) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ScrollText { text, speed, background } => {
                self.open_scroll_text(text, *speed, *background);
                Step::Block
            }
            Action::MoveRoute { target, steps, repeat, skip_blocked, wait } => {
                if self.start_route(target, ctx.owner, steps, *repeat, *skip_blocked, *wait) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::InputNumber { text, var, digits, min, max } => {
                self.open_input(input_box::Ask::Number { min: *min, max: *max, digits: *digits }, text, var);
                Step::Block
            }
            Action::InputText { text, var, max_len } => {
                self.open_input(input_box::Ask::Text { max_len: (*max_len).max(1) }, text, var);
                Step::Block
            }
            Action::StartTimer { name, seconds, shown, function, event } => {
                self.start_timer(name, *seconds, *shown, function, event);
                Step::Continue
            }
            Action::StopTimer { name } => {
                self.world.story.timers.remove(name);
                Step::Continue
            }
            Action::TintScreen { color, seconds, wait } => {
                self.world.on_screen.screen.tint_to(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FlashScreen { color, seconds } => {
                self.flash_screen(*color, *seconds);
                Step::Continue
            }
            Action::FadeOut { seconds, color, wait } => {
                self.world.on_screen.screen.fade_out(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FadeIn { seconds, wait } => {
                let covered = self.world.on_screen.screen.cover.is_some();
                self.world.on_screen.screen.fade_in(*seconds);
                if covered && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ShowImage { texture: sheet, wait, scroll, speed, scale } => {
                if self.show_image(sheet, *wait, *scroll, *speed, *scale) && *wait {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Bark { target, lines, seconds } => {
                // (A character who isn't here, e.g. elsewhere on its daily routine, says nothing.)
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.start_bark(who, lines, *seconds);
                }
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
            Action::Emote { target, emotion, seconds, wait } => {
                match self.emote_target(target, ctx.owner) {
                    Some(who) if self.start_emote(who, emotion, *seconds) && *wait => {
                        let secs = if *seconds > 0.0 { *seconds } else { emotions::DEFAULT_SECONDS };
                        Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                    }
                    Some(_) => Step::Continue,
                    None => {
                        crate::say!(Events, "Show emotion: no character '{target}'");
                        Step::Continue
                    }
                }
            }
            Action::ClearEmote { target } => {
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.clear_emote(who);
                }
                Step::Continue
            }
            Action::Carry { target, prop } => {
                if target.eq_ignore_ascii_case("player") {
                    self.world.person.carrying = prop.clone();
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.loaded.entities[i].person.carrying = prop.clone();
                    // (Kept with the game: a loaded save shows it without the trigger running again.)
                    self.persist(i);
                }
                Step::Continue
            }
            Action::SetFaction { target, faction } => {
                self.set_faction(target, faction, ctx.owner);
                Step::Continue
            }
            Action::ChangeStanding { faction, amount } => {
                self.change_standing(faction, *amount);
                Step::Continue
            }
            Action::HideImage => {
                self.windows.image = None;
                Step::Continue
            }
            Action::TeachSpell { target, spell } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.teach_character(i, spell);
                }
                Step::Continue
            }
            Action::ShopStock { target, item, op, count, price } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.change_stock(i, item, *op, *count, *price);
                }
                Step::Continue
            }
            Action::Mood { target, mood } => {
                self.set_mood(target, mood, ctx.owner);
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
            Action::Quest { quest, op, stage } => {
                // What the quest editor describes around it (step actions, rewards) runs next.
                let follow = self.quest_changed(quest, *op, *stage, ctx.subject);
                if follow.is_empty() {
                    Step::Continue
                } else {
                    Step::Insert(follow)
                }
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
            Action::SetSkill { skill, level } => {
                self.world.set_proficient(skill, *level > 0);
                Step::Continue
            }
            Action::LearnSpell { spell } => {
                match ctx.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => {
                        self.teach_character(i, spell);
                    }
                    None => {
                        self.learn_spell(spell);
                    }
                }
                Step::Continue
            }
            Action::DamageAround { damage, radius, damage_type } => {
                self.damage_around(*damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::PlayerLight { radius, seconds, color, flicker } => {
                self.player_light_for(*radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::Aim { function } => {
                self.start_aim(function);
                Step::Continue
            }
            Action::Fly { sprite, x, y, speed, function } => {
                self.spawn_fly(sprite.clone(), vec2(*x, *y), *speed, function.clone());
                Step::Continue
            }
            Action::Effect { sprite, x, y } => {
                self.spawn_effect(sprite.clone(), vec2(*x, *y));
                Step::Continue
            }
            Action::DamageArea { x, y, radius, damage, damage_type } => {
                let ts = self.ts();
                self.damage_at(vec2(*x, *y) * ts, *damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::LightAt { x, y, radius, seconds, color, flicker } => {
                let ts = self.ts();
                self.light_at(vec2(*x, *y) * ts, *radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::HealArea { x, y, radius, amount } => {
                let ts = self.ts();
                self.heal_area(vec2(*x, *y) * ts, *radius, *amount);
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
            Action::SetUiVisible { visible } => {
                self.hud.hidden = !*visible;
                self.hud.hidden_by_key = false;
                Step::Continue
            }
            Action::Cutscene { function } => {
                self.begin_cutscene(function);
                // A cut-scene asset of that id (from a moment, for a preview), else the script function.
                let from = match &self.events.cutscene_from {
                    Some((id, at)) if id == function => *at,
                    _ => 0.0,
                };
                let body = match self.project.db.cutscene(function) {
                    Some(d) => {
                        self.events.cutscene_from = None;
                        d.actions(from)
                    }
                    None => vec![Action::RunScript { function: function.clone() }],
                };
                let mut steps: Vec<(Action, ActionCtx)> = body.into_iter().map(|a| (a, ctx.clone())).collect();
                steps.push((Action::EndCutscene, ctx.clone()));
                Step::Insert(steps)
            }
            Action::Parallel { actions } => {
                if !actions.is_empty() {
                    let mut r = ActionRunner::default();
                    r.push(actions, ctx);
                    self.events.side.push(r);
                }
                Step::Continue
            }
            Action::EndCutscene => {
                self.end_cutscene();
                Step::Continue
            }
            Action::WalkTo { target, x, y } => {
                if self.walk_to(target, ctx, *x, *y) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Approach { target, to } => {
                if self.approach(target, to, ctx) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Place { target, x, y } => {
                self.place(target, ctx, *x, *y);
                Step::Continue
            }
            Action::Dim { amount, seconds } => {
                self.dim_to(*amount, *seconds);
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
            Action::Autosave => {
                // The event that queued it is still running; it saves once that is done.
                self.saving.autosave_pending = true;
                Step::Continue
            }
            Action::GiveXp { amount, target } => {
                if target.is_empty() || target.eq_ignore_ascii_case("player") {
                    self.give_xp(*amount);
                } else {
                    self.give_member_xp(target, ctx.owner, *amount);
                }
                Step::Continue
            }
            Action::ApplyEffect { target, effect } => {
                self.apply_effect(target, ctx.owner, effect);
                Step::Continue
            }
            Action::CureEffect { target, kind } => {
                self.cure_effect(target, ctx.owner, *kind);
                Step::Continue
            }
            Action::Shake { seconds, strength } => {
                self.shake_screen(*seconds, *strength);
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
            Action::Sleep { hours } | Action::LongRest { hours } => {
                if self.start_sleep(*hours) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::ShortRest => {
                self.open_short_rest();
                Step::Continue
            }
            Action::StartCombat => {
                self.start_combat(false, false);
                Step::Continue
            }
            Action::SetClass { target, class, level } => {
                self.set_class_of(target, class, *level, ctx.owner);
                Step::Continue
            }
            Action::CastSpell { spell, target, free } => {
                self.cast_spell_action(spell, target, *free, ctx.owner, ctx.subject.unwrap_or(who::Who::HERO));
                Step::Continue
            }
            Action::GiveMoney { cp } => {
                self.give_money_action(*cp);
                Step::Continue
            }
            Action::TakeMoney { cp } => {
                self.take_money_action(*cp);
                Step::Continue
            }
            Action::Fall { feet } => {
                self.fall(*feet, "", "", None);
                Step::Continue
            }
            Action::Nourish { food, water } => {
                // (Who uses the item eats or drinks it, a party member too.)
                self.nourish(ctx.member().map_or(super::who::Who::HERO, super::who::Who::of), *food, *water);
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
            Action::HeroicInspiration => {
                self.give_inspiration(ctx.member().map_or(Who::HERO, Who::of));
                Step::Continue
            }
            Action::GiveFeat { feat } => {
                self.give_feat(feat);
                Step::Continue
            }
            Action::LiftCurse { target } => {
                self.curse_named(target, ctx.owner, None);
                Step::Continue
            }
            Action::ClimbOut { target } => {
                let who = self.who_named(target, ctx.owner);
                match who {
                    Some(w) => {
                        if let Err(why) = self.climb_out(w) {
                            crate::say!(Events, "Climb out: {target}: {why}");
                        }
                    }
                    None => crate::say!(Events, "Climb out: no character '{target}' on this map"),
                }
                Step::Continue
            }
            Action::SetAlignment { law, morality } => {
                self.set_alignment_axes(*law, *morality);
                Step::Continue
            }
            Action::SetGod { god } => {
                self.set_god(god);
                Step::Continue
            }
            Action::DisarmTrap { target } => {
                self.disarm_named_trap(target);
                Step::Continue
            }
            Action::Poison { target, item } => {
                self.poison_named(target, ctx.owner, item);
                Step::Continue
            }
            Action::ChangeShape { who, form, keep_hp } => {
                match self.entity_index(who, ctx.owner).filter(|&i| self.loaded.entities[i].kind == EntityKind::Character) {
                    Some(i) => self.change_shape(i, form, *keep_hp),
                    None => crate::say!(Events, "Change shape: no character '{who}' here"),
                }
                Step::Continue
            }
            // (Set off by a party member: that member catches it, or is cured; 0.44.)
            Action::ExposeDisease { disease, save } => {
                self.expose_disease(ctx.subject.unwrap_or(who::Who::HERO), disease, *save);
                Step::Continue
            }
            Action::CureDisease { disease } => {
                self.cure_disease(ctx.subject.unwrap_or(who::Who::HERO), disease);
                Step::Continue
            }
            // (The runner skips it; here for anything that executes actions on its own.)
            Action::Off { .. } => Step::Continue,
            Action::DamageProp { target, amount, damage_type } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.object_of(i).is_some()) {
                    Some(i) => {
                        let n = self.object_of(i).map_or(0, |o| o.damage_taken(*amount, *damage_type));
                        self.damage_object(i, n);
                    }
                    None => crate::say!(Events, "Damage prop: no prop '{target}' with object statistics here"),
                }
                Step::Continue
            }
            Action::GroupCheck { what, dc, then, otherwise } => {
                let branch = if self.group_check(what, *dc) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            Action::Contest { what, target, against, then, otherwise } => {
                let branch = if self.contest(what, target, against, ctx.owner) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            Action::Lockpick { difficulty, var } => {
                let picked = self.pick_check(*difficulty).is_some_and(|r| r.success == Some(true));
                if !var.trim().is_empty() {
                    self.world.set_var(var, picked as i64);
                }
                Step::Continue
            }
            Action::UnlockAchievement { id } => {
                self.unlock_achievement(id);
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
            Action::Emit { name } => {
                Step::Insert(self.collect(&GameEvent::Custom { name: name.clone() }, &Source::Broadcast))
            }
            Action::RunScript { function } => {
                self.sync_script_player();
                self.script_event(ctx);
                self.enter_subject(ctx);
                let actions = self.scripts.call(&mut self.world, function, ctx.owner);
                self.scripts.set_speaker(None);
                Step::Insert(actions.into_iter().map(|a| (a, ctx.clone())).collect())
            }
            // Handled by the runner itself.
            Action::GiveItem { .. }
            | Action::TakeItem { .. }
            | Action::SetFlag { .. }
            | Action::SetVar { .. }
            | Action::Wait { .. }
            | Action::If { .. }
            | Action::Check { .. }
            | Action::Roll { .. } => Step::Continue,
        }
    }

    fn blocked(&mut self) -> bool {
        // (Only those that really move: a stale target of one away or inactive would hold it for ever.)
        // (Nor those on a move route the event doesn't wait for: a scene's next line is said while they walk.)
        let walking = self.player().move_target.is_some_and(|to| !self.strolls(Who::HERO, to)) || self.loaded.entities.iter().any(|e| e.walks() && e.body.move_target.is_some_and(|to| !self.strolls(e.who(), to)));
        if !walking {
            // Characters that walked up to someone turn to face them.
            self.apply_face_after();
        }
        self.screen_says(Rule::EventWaits) || !matches!(self.map_change.fade, Fade::None) || walking || self.route_waiting()
    }

    fn script_condition(&mut self, function: &str, ctx: &ActionCtx) -> bool {
        self.sync_script_player();
        self.script_event(ctx);
        self.enter_subject(ctx);
        let holds = self.scripts.condition(&mut self.world, function, ctx.owner);
        self.scripts.set_speaker(None);
        holds
    }

    fn standing(&mut self, faction: &str) -> i32 {
        Game::standing(self, faction)
    }

    fn pose(&mut self, target: &str, ctx: &ActionCtx) -> String {
        if target.eq_ignore_ascii_case("player") {
            return self.pose_name().to_string();
        }
        self.entity_index(target, ctx.owner).map_or(String::new(), |i| self.npc_pose(i).to_string())
    }

    fn prop_state(&mut self, target: &str, ctx: &ActionCtx) -> Option<String> {
        let i = self.entity_index(target, ctx.owner)?;
        let e = &self.loaded.entities[i];
        self.project.db.prop(&e.def).map(|d| d.state_name(e.state).to_string())
    }

    fn item_given(&mut self, item: &str, count: u32, lost: u32) {
        let name = self.project.db.item(item).map_or(item.to_string(), |d| d.name.clone());
        if count > 0 {
            self.audio.play(&self.project.config.sfx.pickup);
            self.ui.toast(if count > 1 { format!("Got {name} x{count}") } else { format!("Got {name}") });
        }
        if lost > 0 {
            self.say_lost(item, lost);
        }
    }

    fn give_event_item(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        // (What an item used gives: said in one line at the frame's end.)
        if !ctx.item.is_empty() {
            self.give_unpacked(ctx, item, count);
            return;
        }
        match ctx.member() {
            Some(m) => self.give_member(m, item, count),
            None => {
                let lost = self.world.give_item(item, count);
                self.item_given(item, count - lost, lost);
            }
        }
    }

    fn give_to_member(&mut self, member: u32, item: &str, count: u32) {
        self.give_member(member, item, count);
    }

    fn take_from_member(&mut self, member: u32, item: &str, count: u32) {
        self.bag_take(who::Who::of(member), item, count);
    }

    fn member_condition(&mut self, member: u32, cond: &crate::events::Cond) -> Option<bool> {
        self.member_cond(member, cond)
    }

    fn hero_has_feature(&mut self, feature: &str) -> bool {
        self.who_features(who::Who::HERO).iter().any(|f| f == feature)
    }

    fn event_check(&mut self, ctx: &ActionCtx, what: &str, save: bool, dc: i32, mode: crate::srd::Mode) -> bool {
        self.check_by_subject(ctx.subject, what, save, dc, mode)
    }
}
