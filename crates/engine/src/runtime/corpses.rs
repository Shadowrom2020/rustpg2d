//! Corpses: a defeated character stays where it fell, lying in its body's last frame, and holds
//! its loot (its loot table rolled once, everything it wore and carried) as a container does: the
//! pointer frames it, E or a right-click opens the loot window. An emptied corpse isn't framed. A
//! corpse goes when the hero leaves its map or after the project's `corpse_minutes` of game time;
//! what it still holds then lies on the ground as left-behind loot, which goes a further
//! `ground_loot_hours` later, quest items excepted (`WorldState::decay_ground_loot`). Saved in
//! `WorldState.maps.corpses`, their contents in `containers` under the corpse's own uid
//! ([`crate::state::CORPSE_UID_BASE`]).
//!
//! The corpse is an entity of its own (inactive, `RtEntity.lying.corpse` naming the character it
//! was): a spawned character's entity is taken out once defeated, and a placed one's stays as
//! the map's (saved as defeated). Knocked-out characters, downed companions and vanished summons
//! leave none. A party member who died leaves its body as a corpse that holds the body itself too (`dead_members.rs`).

use gfx::prelude::*;

use super::bodies::Fall;
use super::{Game, RtEntity};
use crate::defs::{Appearance, Behavior, EquipSlot, LootEntry};
use crate::entity::{EntityInstance, EntityKind};
use crate::events::GameEvent;
use crate::inventory::{Inventory, ItemStack};
use crate::state::{Corpse, Equipment};

/// A corpse's loot window has at least this many slots (one row).
const CORPSE_SLOTS: usize = 6;

/// Where the `k`th stack left on the ground lies around a corpse's feet (world pixels before the
/// game's unit): a few spots close by, then a ring outside them.
pub(super) fn loot_spot(k: usize) -> Vec2 {
    const SPOTS: [(f32, f32); 6] = [(0.0, 0.0), (10.0, 4.0), (-10.0, 4.0), (0.0, 9.0), (10.0, -5.0), (-10.0, -5.0)];
    match SPOTS.get(k) {
        Some(&(x, y)) => vec2(x, y),
        None => {
            let a = k as f32 * 2.4 + 0.6;
            vec2(a.cos() * 14.0, a.sin() * 8.0 + 4.0)
        }
    }
}

impl Game {
    /// How long a corpse lies (game hours).
    fn corpse_hours(&self) -> f64 {
        self.project.config.corpse_minutes as f64 / 60.0
    }

    /// Defeated character `i` (not knocked out, not a companion) stays where it fell as a corpse
    /// holding its loot: `loot` rolled now, and everything it wore and carried. Its body (the fall
    /// begun in [`Game::body_falls`]) goes over to the corpse, which stays. False when the project
    /// has no corpses (`corpse_minutes` 0): the caller puts the loot on the ground.
    pub(super) fn leave_corpse(&mut self, i: usize, loot: &[LootEntry]) -> bool {
        if self.project.config.corpse_minutes == 0 || self.loaded.map.name.is_empty() {
            return false;
        }
        let e = &mut self.loaded.entities[i];
        let crate::state::NpcItems { equipment: worn, inventory: carried } = std::mem::take(&mut e.person.things);
        let fall = e.lying.fall.take();
        if !worn.is_empty() || !carried.is_empty() {
            self.persist_npc_items(i);
        }
        let mut stacks: Vec<ItemStack> = crate::defs::roll_loot(loot, || rand::gen_range(0.0, 1.0), |lo, hi| rand::gen_range(lo, hi + 1)).into_iter().map(|(item, n)| ItemStack::new(&item, n)).collect();
        stacks.extend(worn.stacks().cloned());
        stacks.extend(carried);
        let map = self.loaded.map.name.clone();
        let e = &self.loaded.entities[i];
        let c = Corpse { uid: self.world.next_corpse_uid(&map), of: e.uid, def: e.def.clone(), name: e.name.clone(), x: e.body.pos.x, y: e.body.pos.y, facing: e.body.facing, at: self.world.total_hours(), worn, member: String::new() };
        // (As it looked when it fell, its own look or a shape it kept.)
        let look = e.person.appearance.clone();
        self.put_corpse(c, &stacks, Some(look), fall);
        true
    }

    /// Lays corpse `c` on this map holding `stacks` (in order; at least a row of slots), drawn with `look` (None: its
    /// definition's, a placed one's own) lying, or falling on from `fall` (the fall begun as it died).
    pub(super) fn put_corpse(&mut self, c: Corpse, stacks: &[ItemStack], look: Option<Appearance>, fall: Option<Fall>) {
        let map = self.loaded.map.name.clone();
        let limits = self.world.hero.inventory.limits();
        let mut inv = Inventory::with_stacks(0, &[], limits.clone());
        let slots: usize = stacks.iter().map(|s| s.count.div_ceil(inv.max_stack(&s.item)) as usize).sum();
        inv = Inventory::with_stacks(slots.max(CORPSE_SLOTS), stacks, limits);
        self.world.maps.containers.entry(map.clone()).or_default().insert(c.uid, inv);
        let placed = self.member_placed(&c);
        let mut rt = self.corpse_entity(&c, placed.as_ref());
        if let Some(look) = look {
            rt.person.appearance = look;
        }
        rt.lying.fall = Some(Fall { stays: true, ..fall.unwrap_or_else(Fall::lying) });
        self.world.maps.corpses.entry(map).or_default().push(c);
        self.loaded.entities.push(rt);
    }

    /// A dead party member's corpse: the character placed where it belongs, for its own look (None: anyone else's).
    fn member_placed(&self, c: &Corpse) -> Option<EntityInstance> {
        let (map, uid) = c.member.rsplit_once(':')?;
        self.placed_instance(map, uid.parse().ok()?)
    }

    /// The entity of corpse `c` (`placed`: the placed character it was, for its own look).
    fn corpse_entity(&self, c: &Corpse, placed: Option<&EntityInstance>) -> RtEntity {
        let mut rt = self.new_rt_entity(EntityKind::Character, &c.def, c.uid, &c.name, vec2(c.x, c.y), c.facing, false);
        if let Some(a) = placed.and_then(|p| p.appearance.as_ref()) {
            rt.person.appearance = Appearance { size: rt.person.appearance.size, ..a.clone() };
        }
        rt.person.things = crate::state::NpcItems { equipment: c.worn.clone(), ..Default::default() };
        rt.person.loot.clear();
        (rt.own_hp, rt.max_hp, rt.hostile, rt.solid, rt.faction, rt.behavior) = (0, 0, false, false, None, Behavior::Static);
        rt.lying.corpse = Some(c.of);
        rt.lying.fall = Some(Fall { stays: true, ..Fall::lying() });
        rt
    }

    /// The corpses lying on map `map` as it is entered (or a save loaded): lying already.
    pub(super) fn build_corpses(&self, map: &crate::map::Map) -> Vec<RtEntity> {
        let list = self.world.maps.corpses.get(&map.name).into_iter().flatten();
        list.map(|c| match self.member_placed(c) {
            Some(p) => self.corpse_entity(c, Some(&p)),
            None if !c.member.is_empty() => self.corpse_entity(c, None),
            None => self.corpse_entity(c, map.entities.iter().find(|p| p.uid == c.of && p.kind == EntityKind::Character)),
        })
        .collect()
    }

    /// How many items corpse entity `i` still holds (0 for anything else).
    fn corpse_holds(&self, i: usize) -> u32 {
        let e = &self.loaded.entities[i];
        if e.lying.corpse.is_none() {
            return 0;
        }
        self.world.corpse_items(&self.loaded.map.name, e.uid).unwrap_or(0)
    }

    /// Whether entity `i` is a corpse that still holds something: the pointer frames it, E and a
    /// right-click open it.
    pub(super) fn openable_corpse(&self, i: usize) -> bool {
        self.corpse_holds(i) > 0
    }

    /// The nearest body that still holds something (`item`, when it isn't "") is walked to and opened, as a right-click on it
    /// does (autoplay `lootbody`): its name and tile, else why not.
    pub fn loot_nearest_body(&mut self, item: &str) -> Result<String, String> {
        let _in = self.put_in_place();
        if self.fight.is_some() || self.menu_open() || self.inventory_open() || self.ui.dialog_open() || self.events.runner.busy() {
            return Err("refused: a fight, a window, a dialog or an event is on".into());
        }
        let (map, me) = (self.loaded.map.name.clone(), self.walked_body().pos);
        let holds = |uid: u32| item.is_empty() || self.world.maps.containers.get(&map).and_then(|m| m.get(&uid)).is_some_and(|c| c.count(item) > 0);
        let near = (0..self.loaded.entities.len()).filter(|&i| self.openable_corpse(i) && holds(self.loaded.entities[i].uid));
        let mut bodies: Vec<usize> = near.collect();
        bodies.sort_by(|&a, &b| self.loaded.entities[a].body.pos.distance(me).total_cmp(&self.loaded.entities[b].body.pos.distance(me)));
        // (One nobody gets to is passed over: at the bottom of a chasm, behind a wall.)
        for i in bodies {
            let (uid, t) = (self.loaded.entities[i].uid, self.tile_of(self.loaded.entities[i].body.pos));
            if self.order_interact(uid) {
                return Ok(format!("{} at {},{}", self.corpse_name(uid).unwrap_or_default(), t.0, t.1));
            }
        }
        Err(if item.is_empty() { "no body with something in it to get to".into() } else { format!("no body holding '{item}' to get to") })
    }

    /// The corpse's name for its loot window: the character's (None: `uid` is no corpse here).
    pub(super) fn corpse_name(&self, uid: u32) -> Option<String> {
        // (A party member's body: the name it had in the party.)
        let member = self.world.maps.corpses.get(&self.loaded.map.name).into_iter().flatten().find(|c| c.uid == uid && !c.member.is_empty());
        if let Some(d) = member.and_then(|c| self.world.party.dead.iter().find(|d| d.key() == c.member)) {
            return Some(self.dead_name(d));
        }
        self.loaded.entities.iter().any(|e| e.uid == uid && e.lying.corpse.is_some()).then(|| self.entity_display_name(uid)).flatten()
    }

    /// E or a right-click on corpse `i`: its loot window opens (once the events running now are
    /// done, as a chest's).
    pub(super) fn open_corpse(&mut self, i: usize) {
        let held = self.corpse_holds(i);
        if held == 0 {
            return;
        }
        let uid = self.loaded.entities[i].uid;
        // (A member walked alone takes what it holds into its own bag, `walking.rs`: its *When looted* triggers then.)
        if let Some(m) = self.walked() {
            if self.member_loots(m, uid) > 0 {
                self.fire(GameEvent::Looted, super::Source::Entity(uid));
            }
            return;
        }
        self.inv.pending_loot = Some(uid);
        self.inv.corpse = Some((uid, held));
    }

    /// What it wore that the corpse still holds (drawn on its body; what was taken is gone).
    pub(super) fn corpse_worn(&self, e: &RtEntity) -> Equipment {
        let mut worn = e.person.things.equipment.clone();
        let inv = self.world.maps.containers.get(&self.loaded.map.name).and_then(|m| m.get(&e.uid));
        for s in EquipSlot::ALL {
            if worn.item(s).is_some_and(|item| inv.is_none_or(|inv| inv.count(item) == 0)) {
                *worn.slot_mut(s) = None;
            }
        }
        worn
    }

    /// Every frame: a corpse's loot window that closed with things taken fires its *When looted*
    /// triggers; corpses whose time is up go (what they hold to the ground); left-behind loot
    /// whose time is up goes, on every map.
    pub(super) fn update_corpses(&mut self) {
        if let Some((uid, held)) = self.inv.corpse.filter(|(uid, _)| self.inv.looting_uid() != Some(*uid) && self.inv.pending_loot != Some(*uid)) {
            self.inv.corpse = None;
            if self.world.corpse_items(&self.loaded.map.name, uid).is_some_and(|n| n < held) {
                self.fire(GameEvent::Looted, super::Source::Entity(uid));
            }
        }
        if self.loaded.map.name.is_empty() {
            return;
        }
        // (A dead member's body taken out of its corpse: carried now, `dead_members.rs`.)
        self.bodies_taken();
        let (map, now, hours) = (self.loaded.map.name.clone(), self.world.total_hours(), self.corpse_hours());
        let due: Vec<(u32, f64)> = self.world.maps.corpses.get(&map).into_iter().flatten().filter(|c| c.at + hours <= now).map(|c| (c.uid, c.at + hours)).collect();
        for (uid, at) in due {
            self.corpse_goes(&map, uid, at);
        }
        let db = &self.project.db;
        let gone = self.world.decay_ground_loot(now, self.project.config.ground_loot_hours as f64, |item| db.item(item).is_some_and(|d| d.quest), &map);
        if !gone.is_empty() {
            self.loaded.entities.retain(|e| !gone.contains(&e.uid));
        }
    }

    /// The hero leaves map `map` (for another): its corpses go now, what they hold to the ground.
    pub(super) fn corpses_left_behind(&mut self, map: &str) {
        let now = self.world.total_hours();
        let all: Vec<u32> = self.world.maps.corpses.get(map).into_iter().flatten().map(|c| c.uid).collect();
        for uid in all {
            self.corpse_goes(map, uid, now);
        }
    }

    /// Corpse `uid` of `map` goes (at game hour `at`): what it still holds lies on the ground
    /// around where it lay, left-behind loot from then on.
    fn corpse_goes(&mut self, map: &str, uid: u32, at: f64) {
        let Some((c, mut held)) = self.world.remove_corpse(map, uid) else { return };
        // (A dead member's body decays with its corpse, and any body it held: the member stays dead, its body gone.)
        held.retain(|s| crate::state::body_of(&s.item).is_none());
        let here = map == self.loaded.map.name;
        if here {
            if self.inv.looting_uid() == Some(uid) {
                self.inv.close();
            }
            self.loaded.entities.retain(|e| !(e.uid == uid && e.lying.corpse.is_some()));
        }
        let (feet, u, merge) = (vec2(c.x, c.y), self.u(), self.ts() * 0.5);
        for (k, s) in held.into_iter().enumerate() {
            let pos = feet + loot_spot(k) * u;
            if here {
                self.place_pile(s, pos, Some(at));
            } else {
                self.world.add_dropped_at(map, s, (pos.x, pos.y), merge, Some(at));
            }
        }
    }

    /// `corpses=`: the corpses on this map, `NAME#UID@X,Y:ITEMS:MIN[:open]` (its name, else its
    /// definition; its tile; how many items it still holds; whole minutes of game time left;
    /// `:open` while its loot window is); `-` for none.
    pub(super) fn corpses_status(&self) -> String {
        let (ts, map, now, hours) = (self.ts(), &self.loaded.map.name, self.world.total_hours(), self.corpse_hours());
        let list: Vec<String> = self
            .world
            .maps.corpses
            .get(map)
            .into_iter()
            .flatten()
            .map(|c| {
                let who = if c.name.is_empty() { &c.def } else { &c.name };
                let left = ((c.at + hours - now) * 60.0).max(0.0).floor();
                let open = if self.inv.looting_uid() == Some(c.uid) { ":open" } else { "" };
                format!("{who}#{}@{},{}:{}:{left}{open}", c.uid, (c.x / ts).floor(), ((c.y - 1.0) / ts).floor(), self.world.corpse_items(map, c.uid).unwrap_or(0))
            })
            .collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(",")
        }
    }

    /// `ground_loot=`: loot left behind on this map's ground, `ITEMxN@X,Y:LEFT` (LEFT: game hours
    /// before it goes, one decimal; `stays` for a quest item, `never` when the project keeps it);
    /// `-` for none.
    pub(super) fn ground_loot_status(&self) -> String {
        let (ts, now, hours) = (self.ts(), self.world.total_hours(), self.project.config.ground_loot_hours as f64);
        let list: Vec<String> = self
            .world
            .maps.dropped
            .get(&self.loaded.map.name)
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let at = p.loot_at?;
                let left = if self.project.db.item(&p.item).is_some_and(|d| d.quest) {
                    "stays".to_string()
                } else if hours <= 0.0 {
                    "never".to_string()
                } else {
                    format!("{:.1}", (at + hours - now).max(0.0))
                };
                Some(format!("{}x{}@{},{}:{left}", p.item, p.count, (p.x / ts).floor(), ((p.y - 1.0) / ts).floor()))
            })
            .collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(",")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_lies_in_spots_of_its_own_around_the_feet() {
        let spots: Vec<Vec2> = (0..12).map(loot_spot).collect();
        assert_eq!(spots[0], Vec2::ZERO);
        for (k, s) in spots.iter().enumerate() {
            assert!(s.length() <= 16.0, "{k}: {s}");
            assert!(!spots[..k].contains(s), "{k} shares {s}");
        }
    }
}
