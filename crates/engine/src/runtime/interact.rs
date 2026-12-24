//! What the player does: walking by the keys ([`Game::update_player`]), what is in front and within reach (counters, who has
//! something to say, walls between), using it ([`Game::interact_entity`]) and using an item ([`Game::use_item`]).

use super::*;

/// Whether an item is drunk as a Bonus Action in a fight (SRD 5.2.1, *Using a Potion*: drinking a potion or giving it
/// takes one; Antitoxin likewise): the SRD's potions, elixirs, philters and antitoxin by their SRD id.
pub(super) fn drunk_as_bonus(d: &crate::defs::ItemDef) -> bool {
    let srd = d.srd.as_str();
    d.consumable && (["potion-", "elixir-", "philter-"].iter().any(|p| srd.starts_with(p)) || srd.starts_with("antitoxin"))
}

const CLIMB_SPEED: f32 = 0.6;

/// Seconds between two hits while E is held (Options › Accessibility › Hold to repeat).
pub(super) const HOLD_REPEAT: f32 = 0.45;

impl Game {
    pub(super) fn update_player(&mut self, dt: f32, frozen: bool, key_consumed: bool) {
        let ts = self.ts();
        // A party member walked alone (`walking.rs`): the keys and the clicks move it instead of the hero, who stands where
        // they are (on furniture, in the air or walked by a script, as ever).
        let member = self.walked();
        if member.is_some() {
            self.player_mut().moving = false;
        }
        // On furniture: stays there (frozen: dialogs) until a key stands the player up.
        if let Some(s) = &self.seat {
            if frozen {
                (self.player_mut().pos, self.player_mut().moving) = (s.pos, false);
                return;
            }
            if member.is_none() && self.update_seat(key_consumed) {
                return;
            }
        }
        // A member walked alone on furniture (`furniture.rs`): stays there until a key stands it up.
        if let Some(i) = member.filter(|&i| self.loaded.entities[i].npc_seat.is_some()) {
            if frozen || self.update_member_seat(i, key_consumed) {
                return;
            }
        }
        // In the air (a jump over a pit or a chasm): the hop's route moves the one walked.
        if self.route_jumping(self.walked_walker()) {
            return;
        }
        if let Some(target) = self.player().move_target {
            let speed = if self.fight.is_some() { self.player().speed.max(FIGHT_WALK * ts) } else { self.player().speed };
            let (pos, done) = step_towards(self.player().pos, target, speed * dt);
            self.player_mut().facing = Facing::from_vec(target.x - pos.x, target.y - pos.y).unwrap_or(self.player().facing);
            self.player_mut().pos = pos;
            self.player_mut().moving = !done;
            self.player_mut().animate(dt);
            if done {
                self.player_mut().move_target = None;
            }
            // (A member walked alone walks on meanwhile.)
            if member.is_none() {
                return;
            }
        }
        // In a fight the turns move everyone (`turns/`); at the bottom of a chasm only climbing
        // out does (`chasms.rs`; a member walked alone down there too).
        let hero_down = self.fight.is_none() && self.in_chasm(self.actor());
        if frozen || self.fight.is_some() || hero_down {
            self.walked_body_mut().moving = false;
            if hero_down {
                self.order = None;
                // (E there offers climbing out again, after *Stay*.)
                if !frozen && self.fight.is_none() && !key_consumed && input::act_pressed(Act::Confirm) {
                    self.offer_climb();
                }
            }
            return;
        }
        // Stunned: no moving, attacking or interacting until it wears off (a member walked alone: its own conditions).
        let stunned = match member {
            Some(i) => !crate::srd::conditions::can_act(&self.loaded.entities[i].effects),
            None => self.player_stunned(),
        };
        if stunned {
            self.walked_body_mut().moving = false;
            self.order = None;
            return;
        }

        // The keys move along the screen: up is up the screen (the map's north-west); two keys along a row of tiles.
        let mut keys = Vec2::ZERO;
        if input::act_down(Act::Left) {
            keys.x -= 1.0;
        }
        if input::act_down(Act::Right) {
            keys.x += 1.0;
        }
        if input::act_down(Act::Up) {
            keys.y -= 1.0;
        }
        if input::act_down(Act::Down) {
            keys.y += 1.0;
        }
        let mut dir = render::iso::keys_to_world(keys);
        let mut run = if input::act_down(Act::Run) { 1.8 } else { 1.0 };
        if dir != Vec2::ZERO {
            // Keyboard movement cancels click-to-move.
            self.order = None;
        } else if self.order.is_some() {
            dir = self.steer_order(dt);
            run = 1.0;
            if self.fade_active() {
                return; // the order triggered a transition
            }
        }
        // Sneaking (the party's, one toggle for all): half speed, by keys and by click alike (sneaking doesn't run).
        if self.sneaking() {
            run = stealth::SNEAK_SPEED;
        }
        // On a ladder: only up and down, slower, facing the ladder; drawn towards its middle (the one walked: a member
        // walked alone climbs too, 0.44).
        let climbing = self.climbing();
        if climbing {
            // (Up and down the screen climb.)
            dir = vec2(0.0, if keys.y.abs() > 0.01 { keys.y.signum() } else if dir.y.abs() > 0.01 { dir.y.signum() } else { 0.0 });
            run = CLIMB_SPEED;
            self.walked_body_mut().facing = Facing::Up;
            let mid = (self.walked_tile().0 as f32 + 0.5) * ts;
            let dx = mid - self.walked_body().pos.x;
            if dx.abs() > 0.5 && dir != Vec2::ZERO {
                let step = dx.signum() * dx.abs().min(self.walked_speed() * dt);
                let pos = self.try_move(self.walked_body(), vec2(step, 0.0), self.walked_mover(), false);
                self.walked_body_mut().pos = pos;
            }
        }
        if dir != Vec2::ZERO {
            dir = dir.normalize();
            if let Some(f) = Facing::from_vec(dir.x, dir.y) {
                self.walked_body_mut().facing = if climbing { Facing::Up } else { f };
            }
            let delta = dir * self.walked_speed() * run * dt;
            let before = self.walked_body().pos;
            let after = self.try_move(self.walked_body(), delta, self.walked_mover(), false);
            // (A climbable wall with a DC: no hold, no step onto it; the one walked rolls.)
            let pos = if self.climb_hold(before, after) { after } else { before };
            self.walked_body_mut().pos = pos;
            self.push_past(dir, before, delta.length(), dt);
            let body = self.walked_body_mut();
            body.moving = true;
            body.animate(dt * run);
            let moved = body.pos.distance(before);
            self.walk_step(dir, moved, dt);
        } else {
            self.walked_body_mut().moving = false;
            self.walk_step(Vec2::ZERO, 0.0, dt);
        }
        let at = self.walked_body().pos;

        // Map edges (the whole party goes, `walking.rs`: the map change ends walking alone).
        let m = &self.loaded.map;
        if let Some(link) = m.edges.crossing(at, dir, m.width, m.height, ts).and_then(|edge| m.edges.get(edge).cloned().map(|l| (edge, l))) {
            let (edge, link) = link;
            let target = link.target_map.clone();
            self.transition(&target, Arrival::Edge { edge, pos: at, link });
            return;
        }

        // Zones (the walked one's: it is who steps into a trap, falls, goes through a portal).
        let now = self.zones_at(at);
        let entered: Vec<u32> = now.difference(&self.zones_inside).copied().collect();
        let left: Vec<u32> = self.zones_inside.difference(&now).copied().collect();
        self.zones_inside = now;
        for uid in left {
            self.fire(GameEvent::Leave, Source::Zone(uid));
        }
        let running = run > 1.0;
        for uid in entered {
            self.fire(GameEvent::Enter, Source::Zone(uid));
            // A trap there springs (found or not) unless disarmed.
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Trap { .. })) {
                self.enter_trap_zone(uid);
            }
            // A pit or a ledge: a jump over it, or a fall (the one walked: a member walked alone too).
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Drop { .. })) && self.enter_drop(uid, running) {
                return;
            }
            let portal = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::Portal { target_map, target_spawn, by_door: false } => Some((target_map.clone(), Arrival::Spawn(target_spawn.clone()))),
                ZoneKind::Transition { target_map, target_zone } if !target_map.is_empty() => Some((target_map.clone(), Arrival::Beside(target_zone.clone()))),
                _ => None,
            });
            if let Some((map, arrival)) = portal {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(&map, arrival);
                return;
            }
            // A way out to a world map: its travel screen.
            let exit = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::WorldExit { world, place } => Some((world.clone(), place.clone())),
                _ => None,
            });
            if let Some((world, place)) = exit {
                // (On an encounter's battle map it is the way on, or a flight: `roadside.rs`.)
                // (That fight over or fled from, the journey itself goes on: a battle map's exit names no world of its own.)
                let on_the_road = world.is_empty() && self.world.journey.is_some();
                if self.road_exit_entered() || (!on_the_road && self.open_travel(&world, &place, Some(uid))) {
                    return;
                }
            }
        }

        if !key_consumed && input::act_pressed(Act::Confirm) {
            self.interact();
            self.combat.hold_e = HOLD_REPEAT;
        } else if !key_consumed && self.settings.hold_repeat && input::act_down(Act::Confirm) && !self.ui.dialog_open() {
            // Options › Accessibility › Hold to repeat: E held keeps working a tree or a rock.
            self.combat.hold_e -= dt;
            if self.combat.hold_e <= 0.0 {
                self.combat.hold_e = HOLD_REPEAT;
                if let Some(i) = self.facing_entity().filter(|&i| self.gatherable(i).is_some()) {
                    self.interact_entity(i);
                }
            }
        }
    }

    /// The entity in front of the player, if any.
    /// A character two tiles away in a straight line with a solid tile in between (e.g. a
    /// merchant behind a counter) can be talked to across it.
    pub(super) fn across_counter(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Character || !e.active || e.hostile {
            return false;
        }
        let ((px, py), (ex, ey)) = (self.walked_tile(), self.tile_of(e.body.pos));
        let (dx, dy) = (ex - px, ey - py);
        let straight = (dx.abs() == 2 && dy == 0) || (dy.abs() == 2 && dx == 0);
        let (mx, my) = (px + dx / 2, py + dy / 2);
        // The counter: a solid tile, or a solid prop (a market stall's counter).
        straight && self.counter_between(mx, my)
    }

    /// Whether tile (x, y) is a counter to talk across: a solid tile or a solid prop, but no
    /// wall or other scenery higher than a counter (a wall block, a building, a round room's
    /// ring: who stands behind it is walked round to). A stall someone keeps is placed, not
    /// scenery, and counts.
    pub(super) fn counter_between(&self, x: i32, y: i32) -> bool {
        let m = &self.loaded.map;
        let high = m.in_bounds(x, y) && self.loaded.shot.get((y as u32 * m.width + x as u32) as usize).copied().unwrap_or(false);
        (self.tile_solid(x, y) || self.prop_blocks(x, y)) && !high && !self.loaded.occupancy.base_has(x, y, occupancy::OCC_HIGH)
    }

    /// The friendly character standing right behind prop `c` (seen from the player) — on the far
    /// side of any of its tiles, the nearest to the player first.
    pub(super) fn behind_counter(&self, c: usize) -> Option<usize> {
        let ts = self.ts();
        let (fx, fy) = self.walked_body().facing.dir();
        let (fx, fy) = (fx.round() as i32, fy.round() as i32);
        let r = self.loaded.entities[c].body.rect();
        let tiles: Vec<(i32, i32)> = ((r.y / ts).floor() as i32..=((r.y + r.h - 0.001) / ts).floor() as i32)
            .flat_map(|ty| ((r.x / ts).floor() as i32..=((r.x + r.w - 0.001) / ts).floor() as i32).map(move |tx| (tx, ty)))
            .collect();
        let behind: Vec<(i32, i32)> = tiles.iter().map(|&(x, y)| (x + fx, y + fy)).filter(|t| !tiles.contains(t)).collect();
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.kind == EntityKind::Character && e.active && !e.hostile && behind.contains(&self.tile_of(e.body.pos))
            })
            .min_by(|&a, &b| {
                let me = self.walked_body().pos;
                let (da, db) = (self.loaded.entities[a].body.pos.distance_squared(me), self.loaded.entities[b].body.pos.distance_squared(me));
                da.total_cmp(&db)
            })
    }

    /// The tiles entity `i`'s hitbox covers.
    fn entity_tiles(&self, i: usize) -> Vec<(i32, i32)> {
        let ts = self.ts();
        let r = self.loaded.entities[i].body.rect();
        ((r.y / ts).floor() as i32..=((r.y + r.h - 0.001) / ts).floor() as i32).flat_map(|ty| ((r.x / ts).floor() as i32..=((r.x + r.w - 0.001) / ts).floor() as i32).map(move |tx| (tx, ty))).collect()
    }

    /// Who a click on counter `c` (a market stall) is meant for: the friendly character nearest
    /// to its middle among those standing in it, or merchants (with a shop) right beside it or
    /// at most `reach` tiles straight in front of or behind it. Passers-by don't keep a stall.
    pub(super) fn counter_keeper(&self, c: usize, reach: i32) -> Option<usize> {
        if !self.counter_prop(c) {
            return None;
        }
        let tiles = self.entity_tiles(c);
        let mid = self.loaded.entities[c].body.rect().center();
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                let t = self.tile_of(e.body.pos);
                // Right beside it, or up to `reach` tiles straight in front of or behind it.
                let near = |&(x, y): &(i32, i32)| {
                    let (dx, dy) = ((x - t.0).abs(), (y - t.1).abs());
                    dx.max(dy) <= 1 || (dx == 0 && dy <= reach) || (dy == 0 && dx <= reach)
                };
                let merchant = || self.shop_spec(e.uid).is_some();
                e.kind == EntityKind::Character && e.active && !e.hostile && (tiles.contains(&t) || (tiles.iter().any(near) && merchant()))
            })
            .min_by(|&a, &b| self.loaded.entities[a].body.pos.distance_squared(mid).total_cmp(&self.loaded.entities[b].body.pos.distance_squared(mid)))
    }

    /// Whether character `i` keeps a stall: a merchant (with a shop) standing right beside (not
    /// diagonally) a solid counter at least a tile and a half wide. Players talk to them across it.
    pub(super) fn keeps_counter(&self, i: usize) -> bool {
        if self.shop_spec(self.loaded.entities[i].uid).is_none() {
            return false;
        }
        let t = self.tile_of(self.loaded.entities[i].body.pos);
        let ts = self.ts();
        (0..self.loaded.entities.len()).any(|c| {
            let e = &self.loaded.entities[c];
            c != i
                && e.active
                && e.solid
                && e.kind == EntityKind::Prop
                && e.body.hitbox.x.max(e.body.hitbox.y) >= ts * 1.5
                && self.counter_prop(c)
                && self.entity_tiles(c).iter().any(|&(x, y)| (x - t.0).abs() + (y - t.1).abs() == 1)
        })
    }

    /// A counter: a prop that does nothing itself (a crate) or one marked as a counter
    /// ([`crate::defs::PropDef::counter`], a market stall with a "No one is here" trigger): whoever
    /// keeps it is talked to instead of it.
    pub(super) fn counter_prop(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.kind == EntityKind::Prop && (self.inert_prop(i) || self.project.db.prop(&e.def).is_some_and(|d| d.counter))
    }

    /// A prop E does nothing with (a market stall, a crate): someone across it is talked to. Its
    /// events don't count unless they wait for it to be used (*Interact*, *Use item*): one that
    /// only waits for a search or a fight does nothing when it is clicked.
    fn inert_prop(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop || Self::is_placed_furniture(e.uid) {
            return false;
        }
        !mouse::prop_has_use(self.project.db.prop(&e.def), self.loaded.map.entities.iter().find(|m| m.uid == e.uid))
    }

    /// Whether a click or E does something with entity `i`: what the pointer marks (the yellow
    /// frame), what a right-click walks to and uses, and what E uses in front of the hero all ask
    /// this one rule. Characters and items on the ground always do; a prop does when it has
    /// something of its own to use (an event waiting for it, things in it, a door or a lock, a
    /// seat or a bed, something to gather, a farm plot: everything [`Self::inert_prop`] looks
    /// at), was made a thing to use by hand (its definition's *Interactive*, or a name given to
    /// it where it is placed: events, scripts and quest steps reach it by that), holds a trap the
    /// hero noticed (E disarms it), is something to climb, or is a counter someone keeps (they are
    /// talked to across it). Scenery and furniture without a use do nothing.
    pub(super) fn reacts(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop {
            return true;
        }
        let def = self.project.db.prop(&e.def);
        if !self.inert_prop(i) || mouse::prop_made_usable(def, &e.name) {
            return true;
        }
        let trap = def.and_then(|d| d.trap.as_ref()).is_some_and(|spec| {
            let st = self.trap_state(e.uid);
            st.found && st.armed(spec.reset, self.world.total_hours())
        });
        trap || self.counter_keeper(i, 2).is_some()
    }

    pub(super) fn facing_entity(&self) -> Option<usize> {
        let near = self.facing_entity_near().map(|i| self.user_of(i).unwrap_or(i));
        if near.is_some_and(|i| !self.counter_prop(i)) {
            return near;
        }
        // A counter prop right in front (a market stall, several tiles wide): whoever stands
        // behind any part of it.
        if let Some(i) = near.and_then(|c| self.behind_counter(c)) {
            return Some(i);
        }
        // Nothing (or nothing to use) right in front: someone across a counter in the facing
        // direction? (The rule a click on the counter's tile asks too.)
        let (fx, fy) = self.walked_body().facing.dir();
        let at = self.walked_tile();
        self.talked_across(at, (at.0 + fx.round() as i32, at.1 + fy.round() as i32)).or(near)
    }

    /// Who is talked to across tile `c` from tile `from` straight beside it: E there, facing it,
    /// and a click on that tile ([`Self::counter_tile_keeper`]) both ask this one rule. `c` is what
    /// E reaches across (a solid tile, a solid prop or decoration: a counter), and on its far side
    /// stands a friendly character with something to say ([`Self::talker`]: a shop, an event,
    /// a part in a quest). Not across a wall ([`Self::counter_between`]).
    pub(super) fn talked_across(&self, from: (i32, i32), c: (i32, i32)) -> Option<usize> {
        let d = (c.0 - from.0, c.1 - from.1);
        if d.0.abs() + d.1.abs() != 1 || !self.counter_between(c.0, c.1) {
            return None;
        }
        let far = (c.0 + d.0, c.1 + d.1);
        let mid = vec2((far.0 as f32 + 0.5) * self.ts(), (far.1 as f32 + 0.5) * self.ts());
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.kind == EntityKind::Character && !e.hostile && self.tile_of(e.body.pos) == far && self.talker(i)
            })
            .min_by(|&a, &b| self.loaded.entities[a].body.pos.distance_squared(mid).total_cmp(&self.loaded.entities[b].body.pos.distance_squared(mid)))
    }

    /// A click on tile `c` when it is a counter someone keeps ([`Self::talked_across`]): the keeper
    /// and the tile in front to talk from (free to stand on; the hero's own tile first, else the
    /// nearest to the hero).
    pub(super) fn counter_tile_keeper(&self, c: (i32, i32)) -> Option<(usize, (i32, i32))> {
        let at = self.walked_tile();
        [(0, 1), (0, -1), (1, 0), (-1, 0)]
            .into_iter()
            .map(|d| (c.0 - d.0, c.1 - d.1))
            .filter(|&f| f == at || (self.loaded.map.in_bounds(f.0, f.1) && !self.tile_solid(f.0, f.1) && !self.prop_blocks(f.0, f.1)))
            .filter_map(|f| self.talked_across(f, c).map(|i| (i, f)))
            .min_by_key(|&(_, f)| (f.0 - at.0).abs() + (f.1 - at.1).abs())
    }

    /// The character using furniture `i` (a bed's sleeper): talking to the furniture talks to it.
    pub(super) fn user_of(&self, i: usize) -> Option<usize> {
        let uid = self.loaded.entities[i].uid;
        self.loaded.entities.iter().position(|e| e.active && e.npc_seat.as_ref().is_some_and(|s| s.uid == uid))
    }

    pub(super) fn facing_entity_near(&self) -> Option<usize> {
        let ts = self.ts();
        let me = self.walked_body();
        let (dx, dy) = me.facing.dir();
        let center = me.pos + vec2(dx, dy) * ts * 0.6 - vec2(0.0, me.hitbox.y / 2.0);
        let mine = self.walked().map(|i| self.loaded.entities[i].uid);
        let probe = Rect::new(center.x - ts * 0.4, center.y - ts * 0.4, ts * 0.8, ts * 0.8);
        self.loaded
            .entities
            .iter()
            .enumerate()
            .filter(|(i, e)| (e.active || self.openable_corpse(*i)) && Some(e.uid) != mine && e.body.rect().overlaps(&probe))
            // (Not someone on the other side of a thin wall.)
            .filter(|(i, e)| e.kind != EntityKind::Character || !self.walled_off(*i))
            .min_by(|(_, a), (_, b)| {
                let da = a.body.pos.distance_squared(center);
                let db = b.body.pos.distance_squared(center);
                // (What stands on a rug before the rug.)
                a.flat.cmp(&b.flat).then(da.total_cmp(&db))
            })
            .map(|(i, _)| i)
    }

    /// What E uses right in front of the hero: only what does something ([`Self::reacts`], the
    /// rule the pointer's mark asks too); a counter that does nothing itself stands for whoever
    /// keeps it, as a right-click on it does.
    pub(super) fn front_used(&self) -> Option<usize> {
        self.facing_entity().map(|i| if self.inert_prop(i) { self.counter_keeper(i, 2).unwrap_or(i) } else { i }).filter(|&i| self.reacts(i))
    }

    fn interact(&mut self) {
        let front = self.front_used();
        // A found trap the hero stands in or beside: E disarms it.
        if front.is_none() && self.try_disarm(None) {
            return;
        }
        // Something to use right in front (a crate that does nothing gives way to who is near).
        if let Some(i) = front {
            self.interact_entity(i);
            return;
        }
        // Else who has something to say within reach: in front first, then beside (what the hero
        // stands in or fishes in comes before those beside).
        let (talker, ahead) = self.talker_near().map_or((None, false), |(i, ahead)| (Some(i), ahead));
        let here = self.zones_inside.iter().any(|&uid| self.loaded.map.zones.iter().any(|z| z.uid == uid && z.triggers.iter().any(|t| t.on.matches(&GameEvent::Interact))));
        if let Some(i) = talker.filter(|_| ahead || (!here && self.fishing_target().is_none())) {
            let d = self.loaded.entities[i].body.pos - self.walked_body().pos;
            let me = self.walked_body_mut();
            me.facing = Facing::from_vec(d.x, d.y).unwrap_or(me.facing);
            self.interact_entity(i);
            return;
        }
        for uid in self.zones_inside.clone() {
            self.fire(GameEvent::Interact, Source::Zone(uid));
        }
        // (A member walked alone fishes with its own rod, `minigame.rs`.)
        self.try_fish();
    }

    /// Whether entity `i` has something to say when used: a character with an *Interact* event,
    /// a shop or a part in a quest, a prop with an *Interact* event (a sign). Not companions
    /// (always at the hero's side) nor who can't answer now.
    pub(super) fn talker(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if !e.active || e.hidden || e.away || e.gone || e.companion.is_some() || e.knocked_out {
            return false;
        }
        let interact = self.listens(i, |t| matches!(t, crate::events::TriggerOn::Interact));
        match e.kind {
            EntityKind::Character => {
                let is_me = |who: &str| !who.is_empty() && (who == e.name || who == e.def);
                let quests = || self.project.db.quests.iter().any(|q| is_me(&q.giver) || (0..q.steps.len() as u32).any(|s| q.talk_to(s).is_some_and(is_me)));
                interact || (!e.hostile && (self.shop_spec(e.uid).is_some() || quests())) || self.waits_here(i)
            }
            EntityKind::Prop => interact && !self.counter_prop(i),
            EntityKind::Item => false,
        }
    }

    /// The nearest one with something to say ([`Self::talker`]) on a tile next to the hero's
    /// (diagonals too) with nothing between them that stops a look (a wall, a corner of two):
    /// those in front first, then those beside; never behind the hero. True = in front.
    fn talker_near(&self) -> Option<(usize, bool)> {
        let ts = self.ts();
        let at = self.walked_tile();
        let (fx, fy) = self.walked_body().facing.dir();
        let (fx, fy) = (fx.round() as i32, fy.round() as i32);
        let centre = |t: (i32, i32)| vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts);
        // (A look from tile to tile: nothing tall on the way, and no diagonal squeezed between two.)
        let clear = |to: (i32, i32)| {
            let mut prev = at;
            crate::grid::line_tiles(centre(at), centre(to), ts).all(|t| {
                let squeezed = t.0 != prev.0 && t.1 != prev.1 && self.blocks_shot(t.0, prev.1) && self.blocks_shot(prev.0, t.1);
                let ok = !squeezed && (t == to || !self.blocks_shot(t.0, t.1));
                prev = t;
                ok
            })
        };
        (0..self.loaded.entities.len())
            .filter(|&i| self.talker(i))
            .filter_map(|i| {
                // Its tile nearest to the hero's (a notice board is wide).
                let t = self.entity_tiles(i).into_iter().min_by_key(|t| (t.0 - at.0).abs().max((t.1 - at.1).abs()) * 4 + (t.0 - at.0).abs() + (t.1 - at.1).abs())?;
                let (dx, dy) = (t.0 - at.0, t.1 - at.1);
                let along = dx * fx + dy * fy;
                (dx.abs().max(dy.abs()) <= 1 && along >= 0 && clear(t) && !self.walled_off(i)).then(|| (i, along > 0, self.loaded.entities[i].body.pos.distance_squared(self.walked_body().pos)))
            })
            .min_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)))
            .map(|(i, ahead, _)| (i, ahead))
    }

    /// Whether something solid and tall stands between the hero's feet and entity `i`: a thin
    /// wall or a fence of the Build tool along a tile's edge, a closed door, a rack. Its hitbox
    /// crosses the line from the hero's feet to the nearest point of `i`'s. (A walk over tiles
    /// misses a wall inside the hero's or the other's tile; low things such as counters don't
    /// count: a shopkeeper is talked to across them.)
    pub(super) fn walled_off(&self, i: usize) -> bool {
        self.walled_off_from(self.walked_body().pos, i)
    }

    /// The furniture character `i` lies or sits on (its schedule's bed or seat), by index.
    pub(super) fn furniture_of(&self, i: usize) -> Option<usize> {
        let uid = self.loaded.entities[i].npc_seat.as_ref()?.uid;
        self.uid_index(uid)
    }

    /// [`Self::walled_off`] for feet standing at `from` (a spot a route may end on).
    pub(super) fn walled_off_from(&self, from: Vec2, i: usize) -> bool {
        // (Someone lying in a bed or seated: the nearest point of them or their furniture.)
        let furniture = self.furniture_of(i);
        let target = furniture.map_or(self.loaded.entities[i].body.rect(), |f| self.loaded.entities[i].body.rect().combine_with(self.loaded.entities[f].body.rect()));
        let to = vec2(from.x.clamp(target.x, target.x + target.w), from.y.clamp(target.y, target.y + target.h));
        let crosses = |r: Rect| crate::grid::segment_crosses(from, to, r);
        let props = self.loaded.entities.iter().enumerate().any(|(j, e)| j != i && Some(j) != furniture && e.active && e.solid && e.kind == EntityKind::Prop && !e.low && e.body.turned_at(e.body.pos).map_or_else(|| crosses(e.body.rect()), |t| t.crosses(from, to)));
        if props {
            return true;
        }
        let (x, y) = (from.x.min(to.x), from.y.min(to.y));
        let m = &self.loaded.map;
        self.loaded.decor_index.near(x, y, (from.x - to.x).abs(), (from.y - to.y).abs(), crate::project::TILE_SIZE as f32 * 2.0).any(|k| {
            let d = &m.decor[k as usize];
            self.loaded.decor_looks.get(d.def as usize).is_some_and(|l| {
                let (x, y, w, h) = l.rect_at(d);
                l.solid && !l.low && if l.round || l.room.is_some() || l.turned_at(d).is_some() { l.crossed_at(d, from, to) } else { crosses(Rect::new(x, y, w, h)) }
            })
        })
    }

    pub(super) fn interact_entity(&mut self, i: usize) {
        // A corpse: its loot window (`corpses.rs`).
        if self.loaded.entities[i].corpse.is_some() {
            self.open_corpse(i);
            return;
        }
        if self.loaded.entities[i].knocked_out {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(crate::lang::tr_ui("{} is knocked out").replacen("{}", &name, 1));
            return;
        }
        if self.is_down(i) {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(crate::lang::tr_ui("{} is out cold. Heal them to get them back up.").replacen("{}", &name, 1));
            return;
        }
        {
            let uid = self.loaded.entities[i].uid;
            match self.loaded.entities[i].kind {
                EntityKind::Item => {
                    let (def, count) = (self.loaded.entities[i].def.clone(), self.loaded.entities[i].count.max(1));
                    // (A dropped magic item keeps its used charges.)
                    let spent = self.world.dropped_spent(&self.loaded.map.name, uid);
                    let stack = crate::inventory::ItemStack { spent, ..crate::inventory::ItemStack::new(&def, count) };
                    // (A member walked alone picks it up into its own bag: `walking.rs`.)
                    if let Some(m) = self.walked() {
                        let left = self.member_takes(m, stack);
                        if left < count {
                            self.loaded.entities[i].count = left;
                            self.loaded.entities[i].active = left > 0;
                            self.persist(i);
                        }
                        return;
                    }
                    let left = self.world.hero.inventory.add_stack(stack);
                    if left == count {
                        self.ui.toast("Inventory full".into());
                        return;
                    }
                    // What didn't fit stays on the ground.
                    self.loaded.entities[i].count = left;
                    self.loaded.entities[i].active = left > 0;
                    self.persist(i);
                    self.item_given(&def, count - left, 0);
                    if left > 0 {
                        self.ui.toast("Inventory full".into());
                    }
                }
                EntityKind::Character => {
                    let p = self.walked_body().pos;
                    let ent = &mut self.loaded.entities[i];
                    // A patrolling character stays a moment after being talked to; one at work
                    // stops for a moment.
                    if let Some(pt) = &mut ent.patrol {
                        pt.wait = pt.wait.max(1.5);
                    }
                    ent.act_pause = activities::TALK_PAUSE;
                    // (Someone on furniture keeps its pose.)
                    if ent.npc_seat.is_none() {
                        let e = &mut ent.body;
                        e.facing = Facing::from_vec(p.x - e.pos.x, p.y - e.pos.y).unwrap_or(e.facing);
                        e.moving = false;
                    }
                }
                EntityKind::Prop => {
                    // A trap on it: a found one is disarmed first, a hidden one springs.
                    if self.prop_trap_on_use(i) {
                        return;
                    }
                    // Placed furniture: use it or pick it up? A door: open or close it.
                    if self.ask_furniture(i) || self.use_door(i) {
                        return;
                    }
                    // Open gates / doors (not containers) can be locked again with their key (not the
                    // moment the lock menu opened it).
                    let fresh = self.just_unlocked == Some(uid);
                    if !fresh && self.loaded.entities[i].unlocked && !self.is_container(i) && self.try_relock(i, None) {
                        return;
                    }
                    // A locked prop: the lock menu, what the hero can try (`lockmenu.rs`).
                    if !self.use_locked(i) {
                        return;
                    }
                    if !self.loaded.entities[i].active {
                        return; // e.g. a gate that disappeared on unlocking
                    }
                    // Ore veins, trees...: E is a gathering hit; farm plots plant / harvest (the one who acts: its own tool,
                    // seeds and bag).
                    if self.gather_hit(i) || self.try_farm(i) {
                        return;
                    }
                }
            }
            // Quests: a step leading to this entity is done; after its own Interact triggers
            // (a greeting, what it says asleep) a character says what it has to say about a quest:
            // a Talk step waiting for it, else (not while it lies in bed) an offer or its line for
            // the current step.
            // (One who waits for the party, with nothing of its own to say: asked whether it joins again.)
            if self.loaded.entities[i].kind == EntityKind::Character && self.ask_rejoin(i) {
                return;
            }
            let name = self.loaded.entities[i].name.clone();
            self.quest_reach(&name);
            let own = self.fire(GameEvent::Interact, Source::Entity(uid));
            let awake = self.npc_pose(i) != "lie";
            let fired = self.quest_talk(i, awake) || own;
            match self.loaded.entities[i].kind {
                EntityKind::Prop => {
                    self.try_open_container(i);
                    self.try_use_furniture(i);
                }
                EntityKind::Character => {
                    // Asleep, and nothing to say about it (a Pose condition): just a toast.
                    if !fired && self.npc_pose(i) == "lie" {
                        let name = self.entity_display_name(uid).unwrap_or_default();
                        self.ui.toast(format!("{name} is asleep."));
                        return;
                    }
                    self.try_open_shop(i, true);
                }
                EntityKind::Item => {}
            }
        }
    }

    /// Uses an item the hero carries as the inventory's Use does (autoplay `turn use`).
    pub(super) fn use_item_by_id(&mut self, item: &str) {
        self.use_item(item);
    }

    pub(super) fn use_item(&mut self, item: &str) {
        // Script hook: a use can be stopped.
        if self.hooked("item_use") {
            let m = self.hook("item_use", crate::hooks::map([("item", item.into()), ("cancel", false.into())]));
            if crate::hooks::flag(&m, "cancel") {
                return;
            }
        }
        // An item that casts spells (a wand, a staff): its spell, with charges.
        if self.project.db.item(item).and_then(|d| d.magic.as_ref()).is_some_and(|m| !m.spells.is_empty()) {
            if self.fight.is_some() {
                self.open_item_casts(item);
            } else if let Err(why) = self.cast_from_item_now(item) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
            return;
        }
        if self.project.db.slot_of(item).is_some() {
            self.equip_item(super::turns::Who::Player, item);
            return;
        }
        // Scrolls and spell books (the SRD's rule): a wizard copies the spell, another caster
        // whose list has it casts it once (in a fight it is aimed like Cast), anyone else can't.
        if let Some(spell) = self.project.db.item(item).map(|d| d.teaches.clone()).filter(|s| !s.is_empty()) {
            let consumable = self.project.db.item(item).is_some_and(|d| d.consumable);
            if self.read_scroll(&spell, consumable) && consumable {
                self.world.take_item(item, 1);
            }
            return;
        }
        // An injury or contact poison coats the weapon in hand.
        if self.coat_with(turns::Who::Player, item) {
            return;
        }
        // In a fight using an item is the action of the hero's turn (the Utilize action); a potion
        // (or antitoxin) is drunk as a Bonus Action (SRD 5.2.1, *Using a Potion*).
        let used = if self.project.db.item(item).is_some_and(drunk_as_bonus) { self.fight_bonus_item_use() } else { self.fight_item_use() };
        if let Err(why) = used {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return;
        }
        // Using the right key on a locked prop opens it.
        if let Some(i) = self.facing_entity() {
            if self.active_lock(i).is_some_and(|l| l.key == item) {
                if self.try_unlock(i, Some(item)) && self.loaded.entities[i].active {
                    self.try_open_container(i);
                }
                return;
            }
            // ... and using it on an opened one locks it again (also containers).
            if self.relockable(i).is_some_and(|l| l.key == item) && self.try_relock(i, Some(item)) {
                return;
            }
        }
        // Furniture is placed in front (in a home of the player's).
        if self.place_furniture(item) {
            return;
        }
        // Seeds are planted on the farm plot in front.
        if self.plant_on_facing(item, turns::Who::Player) {
            return;
        }
        // A healing item asks whom to heal while companions are around.
        if self.start_heal_pick(healing::HealSource::Item(item.to_string())) {
            return;
        }
        self.use_item_now(item);
    }

    /// Runs an item's own *on use* triggers.
    fn fire_item_use(&mut self, item: &str) -> bool {
        let actions = self.collect(&GameEvent::UseItem { item: item.to_string() }, &Source::Item(item.to_string()));
        let any = !actions.is_empty();
        for (a, ctx) in actions {
            self.runner.push(&[a], &ctx);
        }
        any
    }

    /// Uses an item on the player / the prop in front (its *UseItem* triggers).
    pub(super) fn use_item_now(&mut self, item: &str) {
        let ev = GameEvent::UseItem { item: item.to_string() };
        // (Its animation on the hero when it does something.)
        let anim = self.project.db.item(item).map(|d| d.use_anim.clone()).unwrap_or_default();
        // A magic item's own effect (a potion's healing), then its triggers.
        let mut fired = self.use_magic_item(item, turns::Who::Player);
        if fired {
            self.animate_on(&anim, animations::AnimTarget::Player);
            self.fire_item_use(item);
            if self.project.db.item(item).is_some_and(|d| d.consumable) {
                self.world.take_item(item, 1);
            }
            return;
        }
        if let Some(i) = self.facing_entity() {
            fired = self.fire(ev.clone(), Source::Entity(self.loaded.entities[i].uid));
        }
        if !fired {
            fired = self.fire_item_use(item);
        }
        if !fired {
            self.ui.toast("Nothing happens.".into());
            return;
        }
        self.animate_on(&anim, animations::AnimTarget::Player);
        if self.project.db.item(item).is_some_and(|d| d.consumable) {
            self.world.take_item(item, 1);
        }
    }

    /// `talk=`: what E reaches now when nothing is right in front, `NAME@x,y:front|beside` (the
    /// definition id for one without a name; `-` = nobody).
    pub(super) fn talk_status(&self) -> String {
        let ts = self.ts();
        self.talker_near().map_or("-".into(), |(i, ahead)| {
            let e = &self.loaded.entities[i];
            let who = if e.name.is_empty() { &e.def } else { &e.name };
            format!("{who}@{},{}:{}", (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor(), if ahead { "front" } else { "beside" })
        })
    }
}

#[cfg(test)]
mod potion_tests {
    #[test]
    fn potions_and_antitoxin_are_drunk_as_a_bonus_action() {
        // (SRD 5.2.1, *Using a Potion*: drinking a potion takes a Bonus Action; other items the Utilize action.)
        let item = |srd: &str, consumable: bool| crate::defs::ItemDef { srd: srd.into(), consumable, ..crate::defs::ItemDef::fresh("x") };
        assert!(super::drunk_as_bonus(&item("potion-of-healing-greater", true)));
        assert!(super::drunk_as_bonus(&item("antitoxin-vial", true)) && super::drunk_as_bonus(&item("elixir-of-health", true)) && super::drunk_as_bonus(&item("philter-of-love", true)));
        assert!(!super::drunk_as_bonus(&item("rations", true)) && !super::drunk_as_bonus(&item("potion-of-healing", false)));
    }
}
