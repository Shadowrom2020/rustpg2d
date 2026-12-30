//! Inventory: what somebody of the party wears and carries, one window for whoever it is opened for. The hero's is the
//! Character tab of the character window (`charwin.rs`): his gear around his figure and his bag. A party member's (clicked
//! in its HUD row, *Gear* in the orders menu, `open_companion(name)`, C / I on its own turn in a fight) stands alone and has
//! a second bag at its right, to hand things over: the hero's, or with more members in the party the one whose name is
//! clicked above it. A container's loot window is its slots and the bag of whoever opened it: the hero, a member walked
//! alone, leading, or on its turn in a fight. A store of the party's (`open_store`, 0.48) is the same window, for a bag that lies
//! on no map. All of it is drawn by `inventory_draw.rs`.
//!
//! A click chooses an item, a double-click or Enter uses it or puts it on (or takes it off), with {key:run} held a light
//! weapon into the left hand; dragged onto a gear slot it is put on, onto another slot it is moved, out of the window it is
//! dropped, as G does; T attunes. Beside a second bag a right-click hands one of a stack over and a click in that bag takes
//! the stack. What it does is asked by who, so it is the same for the hero and a member (`things.rs`, `equipment.rs`,
//! `item_use.rs`).

use gfx::prelude::*;

use super::input::{self, Act};
use super::inventory_draw::{equip_at, equip_cell, Layout, WORN_ROW};
use super::who::Who;
use super::ui::{DragState, SlotEvent};
use super::Game;
use crate::defs::EquipSlot;
use crate::events::Action;
use crate::inventory::{Inventory, ItemStack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// The bag of whoever the window is opened for.
    Bag,
    /// The container looted, or the other bag beside a member's ([`Second`]).
    Second,
    /// What they wear and hold, in the order of [`EquipSlot::ALL`].
    Gear,
}

/// What stands beside the bag, to move things from and to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Second {
    /// A container's slots (its entity's uid).
    Container(u32),
    /// A store of the party's ([`InvUi::store`], `PartyState::stores`).
    Store,
    /// The bag of another of the party.
    Bag(Who),
}

#[derive(Default)]
pub(super) struct InvUi {
    /// Whom the window is opened for, a container's too (None: closed).
    open: Option<Who>,
    second: Option<Second>,
    /// The store open beside the bag ([`Second::Store`]): its name and its title as written.
    store: (String, String),
    /// Container to open once the current event sequence has finished, and who opens it.
    pub pending_loot: Option<(u32, Who)>,
    /// The corpse whose loot window is open (or about to open), and how many items it held when
    /// opened: its *When looted* triggers fire when the window closes with fewer (`corpses.rs`).
    pub corpse: Option<(u32, u32)>,
    pub(super) sel: Option<(Side, usize)>,
    pub(super) drag: DragState<Side>,
}

impl InvUi {
    pub fn is_open(&self) -> bool {
        self.open.is_some() || self.second.is_some()
    }
    /// Whose bag and gear the window shows.
    pub(super) fn whose(&self) -> Who {
        self.open.unwrap_or(Who::HERO)
    }
    /// The party member whose own window it is (not a container's or a store's, which a member looks into).
    fn member(&self) -> Option<u32> {
        self.open.filter(|_| !self.looting())?.npc()
    }
    /// A container or a store stands beside the bag.
    pub(super) fn looting(&self) -> bool {
        matches!(self.second, Some(Second::Container(_) | Second::Store))
    }
    /// The uid of the container being looted.
    pub fn looting_uid(&self) -> Option<u32> {
        match self.second? {
            Second::Container(uid) => Some(uid),
            Second::Bag(_) | Second::Store => None,
        }
    }
    /// Whose bag stands beside a member's.
    pub(super) fn other(&self) -> Option<Who> {
        match self.second? {
            Second::Bag(who) => Some(who),
            Second::Container(_) | Second::Store => None,
        }
    }
    /// The map is left: a loot window open or about to open closes (the character window stays).
    pub fn leave_container(&mut self) {
        if self.looting_uid().is_some() {
            self.close();
        }
        self.pending_loot = None;
        self.corpse = None;
    }
    pub fn close(&mut self) {
        self.open = None;
        self.second = None;
        self.drag = DragState::default();
    }
}

// ---------------------------------------------------------------- opened

impl Game {
    /// A container's or a store's window is open.
    pub(super) fn looting(&self) -> bool {
        self.inv.looting()
    }

    /// The window is open for a party member.
    pub(super) fn companion_win_open(&self) -> bool {
        self.inv.member().is_some()
    }

    /// Opens the hero's inventory (Character tab) with slot 0 of `side` selected.
    pub(super) fn open_inventory(&mut self, side: Side) {
        if self.inv.open != Some(Who::HERO) {
            self.inv.close();
            self.inv.open = Some(Who::HERO);
            self.inv.sel = Some((side, 0));
        }
    }

    /// Opens the window for party member `i` (`Action::OpenCompanion`, HUD row, orders menu), the hero's bag beside its own;
    /// not for a summoned creature, which carries nothing.
    pub(super) fn open_companion_window(&mut self, i: usize) {
        let uid = self.loaded.entities[i].uid;
        if self.member_of_uid(uid).is_none() {
            return;
        }
        self.inv.close();
        (self.inv.open, self.inv.second, self.inv.sel) = (Some(Who::of(uid)), Some(Second::Bag(Who::HERO)), Some((Side::Bag, 0)));
        self.audio.play(&self.project.config.sfx.open_container);
    }

    pub(super) fn inv_select(&mut self, side: Side, i: usize) {
        self.inv.sel = Some((side, i));
    }

    /// The entity index of the member the window is opened for (while it is still here).
    pub(super) fn comp_index(&self) -> Option<usize> {
        let uid = self.inv.member()?;
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// Whose bag may stand beside the member's: the hero's, then every other party member's on this map, in the party's
    /// order; not the dead (a dead member's body is looted, not handed to) nor summoned creatures.
    pub(super) fn bag_choices(&self) -> Vec<(Who, String)> {
        let Some(me) = self.inv.member() else { return Vec::new() };
        let hero = if self.world.person.name.is_empty() { crate::lang::tr_ui("Hero").into_owned() } else { self.world.person.name.clone() };
        let mut out = vec![(Who::HERO, hero)];
        for (j, e) in self.loaded.entities.iter().enumerate() {
            if e.uid != me && e.active && e.companion.as_ref().is_some_and(|l| !l.map.is_empty()) {
                out.push((e.who(), self.display_name(j)));
            }
        }
        out
    }

    fn show_second(&mut self, who: Who) {
        self.inv.second = Some(Second::Bag(who));
        self.inv.sel = Some((Side::Second, 0));
    }

    /// Screen center of a name above the second bag (automated play-throughs): "player" (or "hero"), else a member's name.
    pub fn bag_tab_pos(&self, name: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.comp_index()?;
        let want = if name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("hero") {
            Who::HERO
        } else {
            Who::of(self.loaded.entities.iter().enumerate().find(|(j, e)| e.companion.is_some() && (e.name.eq_ignore_ascii_case(name) || self.display_name(*j).eq_ignore_ascii_case(name)))?.1.uid)
        };
        self.layout().tabs.iter().find(|(who, _)| *who == want).map(|(_, r)| r.center())
    }

    /// Screen center of the leader button of a member's window (automated play-throughs).
    pub fn lead_button_pos(&self) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.comp_index()?;
        self.layout().lead.map(|r| r.center())
    }

    /// The leader button: the member in the window leads, or (it leads already) the hero takes the lead back.
    fn toggle_lead(&mut self) {
        let Some(uid) = self.inv.member() else { return };
        let leads = self.leader_uid() == Some(uid);
        if self.set_leader_uid(if leads { None } else { Some(uid) }) {
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// The title over the container's or the store's slots, in the player's language.
    pub(super) fn second_title(&self) -> String {
        match self.inv.looting_uid() {
            Some(uid) => crate::lang::tr_ui(&self.container_name(uid)).into_owned(),
            None => self.world.expand_text(&self.inv.store.1),
        }
    }

    fn container_name(&self, uid: u32) -> String {
        if let Some(name) = self.corpse_name(uid) {
            return name;
        }
        let def = self.loaded.map.entity(uid).map(|e| e.def.clone()).unwrap_or_default();
        self.project.db.prop(&def).map_or("Container".into(), |d| d.name.clone())
    }

    /// The contents of a container entity on the current map (created from its spec on first use).
    pub(super) fn container_inv(&mut self, uid: u32) -> Option<&mut Inventory> {
        let map = self.loaded.map.name.clone();
        let limits = self.world.hero.inventory.limits();
        if self.world.maps.containers.get(&map).is_none_or(|m| !m.contains_key(&uid)) {
            let e = self.loaded.map.entity(uid)?;
            let spec = self.project.db.container_of(e)?;
            let inv = Inventory::with_stacks(spec.size as usize, &spec.items, limits.clone());
            self.world.maps.containers.entry(map.clone()).or_default().insert(uid, inv);
        }
        let inv = self.world.maps.containers.get_mut(&map)?.get_mut(&uid)?;
        inv.set_limits(limits);
        Some(inv)
    }

    /// Opens a container if its conditions hold (called after its Interact triggers were queued).
    pub(super) fn try_open_container(&mut self, i: usize) {
        let uid = self.loaded.entities[i].uid;
        let Some(spec) = self.loaded.map.entity(uid).and_then(|e| self.project.db.container_of(e)).cloned() else {
            return;
        };
        let ctx = crate::events::runner::ActionCtx { owner: Some(uid), ..Default::default() };
        if !crate::events::runner::conditions_met(self, &spec.conditions, &ctx) {
            let msg = if spec.locked_text.is_empty() { "It's locked.".to_string() } else { crate::lang::tr(&spec.locked_text) };
            self.ui.toast(msg);
            return;
        }
        if !spec.open_state.is_empty() {
            let open = self.project.db.prop(&self.loaded.entities[i].def).and_then(|d| d.state_index(&spec.open_state));
            if open.is_some_and(|s| s != self.loaded.entities[i].state) {
                self.set_prop_state(i, &spec.open_state);
            }
        }
        self.container_inv(uid);
        self.inv.pending_loot = Some((uid, self.actor()));
    }

    /// The slots of a container of this map, as they are.
    fn container_slots(&self, uid: u32) -> Option<&Inventory> {
        self.world.maps.containers.get(&self.loaded.map.name)?.get(&uid)
    }

    /// The slots of `side`'s bag (none: the gear).
    pub(super) fn side_slots(&self, side: Side) -> Option<&Inventory> {
        match (side, self.inv.second) {
            (Side::Bag, _) => self.bag_slots(self.inv.whose()),
            (Side::Second, Some(Second::Container(uid))) => self.container_slots(uid),
            (Side::Second, Some(Second::Store)) => self.world.party.stores.get(&self.inv.store.0),
            (Side::Second, Some(Second::Bag(who))) => self.bag_slots(who),
            _ => None,
        }
    }

    /// The stack shown in a slot of any panel.
    pub(super) fn slot_stack(&self, side: Side, i: usize) -> Option<ItemStack> {
        match side {
            Side::Gear => self.gear(self.inv.whose())?.get(*EquipSlot::ALL.get(i)?).cloned(),
            _ => self.side_slots(side)?.slots.get(i).cloned().flatten(),
        }
    }

    /// The slot of the open loot window (a chest's, a body's, a store's) that holds `item` (its id, or its name as written or as
    /// shown): its number and screen center (autoplay `lootslot`). Else why not.
    pub fn loot_slot_named(&self, item: &str) -> Result<(usize, Vec2), String> {
        let _in = self.put_in_place();
        if !self.looting() {
            return Err("no loot window open".into());
        }
        let slots = self.side_slots(Side::Second).map(|c| c.slots.as_slice()).unwrap_or_default();
        let is = |id: &str| {
            let name = self.project.db.item(id).map_or("", |d| d.name.as_str());
            id == item || name.eq_ignore_ascii_case(item) || self.item_name(id).to_lowercase() == item.to_lowercase()
        };
        let i = slots.iter().position(|s| s.as_ref().is_some_and(|s| is(&s.item))).ok_or_else(|| {
            let held: Vec<String> = slots.iter().flatten().map(|s| format!("{} \"{}\"", s.item, self.item_name(&s.item))).collect();
            format!("nothing called '{item}' in it (it holds {})", if held.is_empty() { "nothing".into() } else { held.join(", ") })
        })?;
        self.slot_screen_pos("chest", i).map(|p| (i, p)).ok_or_else(|| "its slot isn't on the screen".into())
    }

    /// `loot=` for status: the loot window open: who looks into it and what it holds (`edda:[coinx8,potionx1]`), else `-`.
    pub(super) fn loot_status(&self) -> String {
        if !self.looting() {
            return "-".into();
        }
        let held: Vec<String> = self.side_slots(Side::Second).map(|c| c.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect()).unwrap_or_default();
        format!("{}:[{}]", self.who_key(self.inv.whose()), held.join(","))
    }

    /// `stores=` for status: the party's stores, `NAME:USED/SLOTS[potionx2,ropex1]` each (0.48).
    pub(super) fn stores_status(&self) -> Vec<String> {
        let held = |inv: &Inventory| inv.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect::<Vec<_>>().join(",");
        self.world.party.stores.iter().map(|(name, inv)| format!("{name}:{}/{}[{}]", inv.used_slots(), inv.capacity(), held(inv))).collect()
    }

    /// Screen center of a slot (for automated play-throughs). `side`: "equip" (or "gear"); in a member's window "bag" (or
    /// "chest") for its own bag and "player" for the one beside it; else "chest" for the container and "player".
    pub fn slot_screen_pos(&self, side: &str, i: usize) -> Option<Vec2> {
        let _in = self.put_in_place();
        let side = match (side, self.companion_win_open()) {
            ("equip" | "gear", _) => Side::Gear,
            ("chest", false) => Side::Second,
            (_, false) | ("bag" | "companion" | "chest", true) => Side::Bag,
            (_, true) => Side::Second,
        };
        self.layout().grid(side)?.slots.get(i).map(|r| r.center())
    }

    // ------------------------------------------------------------ moved

    /// `fetch_item` took something from the ground: the piles lying on this map show what is left of them.
    fn piles_fetched(&mut self) {
        if !std::mem::take(&mut self.world.asks.piles) {
            return;
        }
        let piles = self.world.maps.dropped.get(&self.loaded.map.name);
        let left = |uid: u32| piles.and_then(|l| l.iter().find(|p| p.uid == uid)).map_or(0, |p| p.count);
        self.loaded.entities.retain_mut(|e| {
            if e.kind != crate::entity::EntityKind::Item || e.uid < crate::state::DROPPED_UID_BASE {
                return true;
            }
            e.count = left(e.uid);
            e.count > 0
        });
    }

    /// Moves things from `side`'s bag into the one beside it (`change`: the one, the other). None without a second.
    fn between<T>(&mut self, from: Side, change: impl FnOnce(&mut Inventory, &mut Inventory) -> T) -> Option<T> {
        match self.inv.second? {
            Second::Bag(other) => {
                let me = self.inv.whose();
                let (a, b) = if from == Side::Bag { (me, other) } else { (other, me) };
                self.between_bags(a, b, change)
            }
            Second::Container(uid) => {
                self.container_inv(uid)?;
                self.sheet(self.inv.whose())?;
                // (Out of the world while things go from one to the other, and back.)
                let mut chest = self.world.maps.containers.get_mut(&self.loaded.map.name)?.remove(&uid)?;
                let out = self.with_bag(self.inv.whose(), |bag| if from == Side::Bag { change(bag, &mut chest) } else { change(&mut chest, bag) });
                self.world.maps.containers.entry(self.loaded.map.name.clone()).or_default().insert(uid, chest);
                out
            }
            Second::Store => {
                self.sheet(self.inv.whose())?;
                let name = self.inv.store.0.clone();
                let mut store = self.world.party.stores.remove(&name)?;
                let out = self.with_bag(self.inv.whose(), |bag| if from == Side::Bag { change(bag, &mut store) } else { change(&mut store, bag) });
                self.world.party.stores.insert(name, store);
                out
            }
        }
    }

    /// Moves `count` (None = all) from a slot to the other bag. Returns how many moved.
    fn move_between(&mut self, from: Side, i: usize, count: Option<u32>) -> u32 {
        let Some(stack) = self.slot_stack(from, i) else { return 0 };
        let Some(moved) = self.between(from, |src, dst| Inventory::transfer(src, i, dst, count)) else { return 0 };
        match (self.inv.other(), from, moved) {
            (Some(other), _, 0) => self.say_bag_full(if from == Side::Bag { other } else { self.inv.whose() }),
            (Some(_), ..) => self.audio.play(&self.project.config.sfx.pickup),
            (None, Side::Bag, 0) => self.ui.toast("No room in here".into()),
            (None, _, 0) => self.say_bag_full(self.inv.whose()),
            (None, Side::Bag, _) => {}
            (None, ..) => {
                if let Some(i) = self.who_index(self.inv.whose()) {
                    self.say_taken(i, &[(stack.item, moved)]);
                    return moved;
                }
                let name = self.project.db.item(&stack.item).map_or(stack.item.clone(), |d| d.name.clone());
                self.ui.toast(if moved > 1 { format!("Took {name} x{moved}") } else { format!("Took {name}") });
            }
        }
        moved
    }

    fn take_all(&mut self) {
        let taken = self.between(Side::Second, |chest, bag| {
            let (mut taken, mut blocked) = (Vec::<(String, u32)>::new(), false);
            for i in 0..chest.capacity() {
                // (A dead member's body is taken by itself, not with the rest.)
                let Some(item) = chest.slots[i].as_ref().filter(|s| crate::state::body_of(&s.item).is_none()).map(|s| s.item.clone()) else { continue };
                let moved = Inventory::transfer(chest, i, bag, None);
                blocked |= chest.slots[i].is_some();
                match taken.iter_mut().find(|t| t.0 == item) {
                    Some(t) => t.1 += moved,
                    None => taken.push((item, moved)),
                }
            }
            taken.retain(|t| t.1 > 0);
            (taken, blocked)
        });
        let Some((taken, blocked)) = taken else { return };
        let moved: u32 = taken.iter().map(|t| t.1).sum();
        if moved > 0 {
            self.audio.play(&self.project.config.sfx.pickup);
        }
        let member = self.who_index(self.inv.whose());
        if let Some(i) = member.filter(|_| moved > 0) {
            self.say_taken(i, &taken);
        }
        if blocked {
            self.say_bag_full(self.inv.whose());
        } else if moved > 0 && member.is_none() {
            self.ui.toast(format!("Took {moved} item(s)"));
        }
    }

    /// Drag & drop between any two slots.
    fn drop_on(&mut self, from: (Side, usize), to: (Side, usize)) {
        if from == to {
            return;
        }
        let me = self.inv.whose();
        match (from.0, to.0) {
            (Side::Gear, Side::Gear) => {}
            (_, Side::Gear) => {
                let target = EquipSlot::ALL[to.1];
                let item = self.slot_stack(from.0, from.1).map(|s| s.item).unwrap_or_default();
                // (A weapon onto the left hand: equipping says why when it can't go there.)
                let fits = crate::hands::slot_takes(&self.project.db, target, &item) || (target == EquipSlot::Offhand && self.project.db.slot_of(&item) == Some(EquipSlot::Weapon));
                if !fits {
                    self.ui.toast(format!("That doesn't go in the {} slot", target.label().to_lowercase()));
                } else if from.0 == Side::Bag {
                    self.equip_from_slot_to(me, from.1, Some(target));
                } else if let Some(other) = self.inv.other() {
                    self.wear_from(me, other, from.1, Some(target));
                }
            }
            (Side::Gear, _) => {
                let into = if to.0 == Side::Bag { Some(me) } else { self.inv.other() };
                if let Some(owner) = into {
                    self.unequip_into(me, EquipSlot::ALL[from.1], owner, Some(to.1));
                }
            }
            (a, b) if a == b => {
                let inv = match (a, self.inv.second) {
                    (Side::Second, Some(Second::Container(uid))) => self.container_inv(uid),
                    (Side::Second, Some(Second::Store)) => self.world.party.stores.get_mut(&self.inv.store.0),
                    (Side::Second, Some(Second::Bag(who))) => self.sheet_mut(who).map(|s| &mut s.inventory),
                    _ => self.sheet_mut(me).map(|s| &mut s.inventory),
                };
                if let Some(inv) = inv {
                    inv.move_slot(from.1, to.1);
                }
            }
            (a, _) => {
                self.between(a, |src, dst| Inventory::transfer_to_slot(src, from.1, dst, to.1));
            }
        }
    }

    /// Drops `count` items (None = the whole stack) of slot `i` of `who`'s bag on the ground before them.
    /// They stay on this map (also in save games) until picked up again.
    pub(super) fn drop_slot(&mut self, who: Who, i: usize, count: Option<u32>) -> bool {
        let taken = self.sheet_mut(who).and_then(|s| {
            let whole = s.inventory.slots.get(i)?.as_ref()?.count;
            s.inventory.take_from_slot(i, count).filter(|t| t.count > 0).map(|t| (whole, t))
        });
        let Some((whole, stack)) = taken else { return false };
        self.things_changed(who);
        let pos = self.drop_position(who);
        // (A whole stack keeps its used charges.)
        let (n, spent) = (stack.count, if stack.count == whole { stack.spent } else { 0 });
        self.place_drop_spent(&stack.item, n, spent, pos);
        let name = self.item_name(&stack.item);
        self.ui.toast(if n > 1 { format!("Dropped {n} {name}") } else { format!("Dropped {name}") });
        self.audio.play(&self.project.config.sfx.pickup);
        true
    }

    /// Where what `who` drops lands: the tile in front of them if it is free, else the free one beside them nearest to it
    /// (no wall between); their own only when none is.
    fn drop_position(&self, who: Who) -> Vec2 {
        use super::occupancy::{OCC_CHAR, OCC_PROP};
        let body = self.who_index(who).map_or(self.player(), |i| &self.loaded.entities[i].body);
        let here = self.tile_of(body.pos);
        let (dx, dy) = body.facing.dir();
        // (By tiles, not by a length ahead of the feet: those stand at the tile's bottom edge, so looking up it was the same one.)
        let (dx, dy) = (dx as i32, dy as i32);
        let (sx, sy) = (-dy, dx);
        let blocked = |t: (i32, i32)| self.tile_blocks_npc(t.0, t.1) || self.loaded.occupancy.has(t.0, t.1, OCC_CHAR | OCC_PROP);
        let free = |t: &(i32, i32)| {
            let corner = (blocked((t.0, here.1)) && blocked((here.0, t.1))) && t.0 != here.0 && t.1 != here.1;
            !blocked(*t) && !corner && !self.loaded.occupancy.step_cut(here, *t)
        };
        // (Ahead 1, 0 or -1, and aside.)
        let around = [(1, 0), (1, 1), (1, -1), (0, 1), (0, -1), (-1, 1), (-1, -1), (-1, 0)];
        around.map(|(a, s)| (here.0 + a * dx + s * sx, here.1 + a * dy + s * sy)).iter().find(|t| free(t)).map_or(body.pos, |t| self.tile_spot(*t))
    }

    /// Puts items on the ground at `pos` on the current map (joining a pile of the same item
    /// close by). They are saved with the game until picked up. Returns the pile's uid.
    pub(super) fn place_drop(&mut self, item: &str, n: u32, pos: Vec2) -> u32 {
        self.place_drop_spent(item, n, 0, pos)
    }

    /// [`Self::place_drop`] for a stack with used charges (`spent`; a pile of its own).
    pub(super) fn place_drop_spent(&mut self, item: &str, n: u32, spent: u32, pos: Vec2) -> u32 {
        self.place_pile(ItemStack { spent, ..ItemStack::new(item, n) }, pos, None)
    }

    /// [`Self::place_drop_spent`] for a whole stack; `loot_at`: loot left behind at that game
    /// hour (it goes a while later, `corpses.rs`), None: the player's (it stays).
    pub(super) fn place_pile(&mut self, stack: ItemStack, pos: Vec2, loot_at: Option<f64>) -> u32 {
        // (A dead member's body is laid down: it lies there as the body again, `dead_members.rs`.)
        if let Some(key) = crate::state::body_of(&stack.item).map(str::to_string) {
            if let Some(uid) = self.lay_body(&key, pos) {
                return uid;
            }
        }
        let map = self.loaded.map.name.clone();
        let (item, n) = (stack.item.clone(), stack.count);
        let (uid, new) = self.world.add_dropped_at(&map, stack, (pos.x, pos.y), self.ts() * 0.5, loot_at);
        if new {
            let mut rt = self.new_rt_entity(crate::entity::EntityKind::Item, &item, uid, "", pos, crate::entity::Facing::Down, true);
            rt.count = n;
            self.loaded.entities.push(rt);
        } else if let Some(e) = self.loaded.entities.iter_mut().find(|e| e.uid == uid) {
            e.count += n;
            e.active = true;
        }
        uid
    }

    // ------------------------------------------------------------ used

    /// Uses slot `i` of the bag: gear is put on (that stack), an item with spells (a staff) casts: it is wielded by dragging
    /// it into the hand; anything else is used by whom the window is opened for.
    fn use_slot(&mut self, i: usize) {
        let me = self.inv.whose();
        let Some(item) = self.slot_stack(Side::Bag, i).map(|s| s.item) else { return };
        let casts = self.project.db.item(&item).and_then(|d| d.magic.as_ref()).is_some_and(|m| !m.spells.is_empty());
        if self.project.db.slot_of(&item).is_some() && !casts {
            self.equip_from_slot(me, i);
            return;
        }
        // (The window goes for what the use began: a dialog or an effect it set off, a spell aimed, a choice of whom to heal, a
        // turn in a fight; else, a pack unpacked or a meal eaten, it stays and shows what the bag holds now.)
        let quiet = self.project.db.item(&item).is_some_and(|d| {
            let mut quiet = true;
            for t in &d.on_use {
                crate::events::walk_actions(&t.actions, &mut |a| quiet &= matches!(a, Action::GiveItem { .. } | Action::TakeItem { .. } | Action::Nourish { .. } | Action::Heal { .. }));
            }
            quiet
        });
        if self.use_item_said(me, &item).is_ok() && (self.fight.is_some() || (self.events.runner.busy() && !quiet) || self.heal_picking() || self.locks.menu.is_some() || self.bar.list.is_some()) {
            self.inv.close();
        }
    }

    /// Uses slot `i` of the bag, or with {key:run} held puts its weapon into the left hand (equipping says why when it
    /// can't go there).
    fn use_or_hold(&mut self, i: usize) {
        let weapon = self.slot_stack(Side::Bag, i).and_then(|s| self.project.db.slot_of(&s.item)) == Some(EquipSlot::Weapon);
        if weapon && input::act_down(Act::Run) {
            self.equip_from_slot_to(self.inv.whose(), i, Some(EquipSlot::Offhand));
        } else {
            self.use_slot(i);
        }
    }

    /// Whether the member the window is opened for has a use for the item of its bag's slot `i` now: gear is put on; else
    /// something to use, in a fight whatever it is on its own turn (what stops it is said).
    fn member_has_use(&self, i: usize) -> bool {
        let Some(d) = self.slot_stack(Side::Bag, i).and_then(|s| self.project.db.item(&s.item)) else { return false };
        let magic = d.magic.as_ref().is_some_and(|m| !m.spells.is_empty() || !m.use_parts.is_empty());
        let used = (d.consumable || !d.on_use.is_empty() || !d.teaches.is_empty() || d.poison.is_some() || magic) && d.coin_cp == 0;
        self.project.db.slot_of(&d.id).is_some() || if self.fight.is_some() { self.played_member() == self.inv.member() } else { used }
    }

    /// Enter (`double`) or a click on a slot.
    fn activate(&mut self, side: Side, i: usize, double: bool) {
        match side {
            Side::Gear if double => {
                self.unequip(self.inv.whose(), EquipSlot::ALL[i], None);
            }
            Side::Bag if !self.looting() => {
                if double {
                    self.use_or_hold(i);
                }
            }
            Side::Gear => {}
            // (A container's window: a click stores or takes; a second bag: a click takes.)
            _ => {
                self.move_between(side, i, None);
            }
        }
    }

    // ------------------------------------------------------------ input

    /// Input of a party member's window. Returns true while open (it takes all input).
    pub(super) fn update_companion_window(&mut self) -> bool {
        // Opened by an event (`open_companion`) once it is over.
        if let Some(uid) = self.windows.pending_companion.take() {
            if let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid && e.active) {
                self.open_companion_window(i);
            }
        }
        if !self.companion_win_open() {
            return false;
        }
        // (It left the party, or died.)
        if self.comp_index().is_none() {
            self.inv.close();
            return false;
        }
        // (The other one whose bag is shown did: the hero's again.)
        if !self.bag_choices().iter().any(|(who, _)| Some(*who) == self.inv.other()) {
            self.inv.second = Some(Second::Bag(Who::HERO));
        }
        self.window_input();
        true
    }

    /// Handles the hero's inventory and the loot window, whoever loots; closed, the HUD's buttons and the action bar. Returns (key
    /// consumed, mouse consumed).
    pub(super) fn update_inventory_ui(&mut self, allow: bool, key_consumed: bool) -> (bool, bool) {
        self.piles_fetched();
        if !allow {
            return (false, false);
        }
        // (A store a script asked for, beside the bag of whoever set the event off.)
        if let Some(ask) = self.world.asks.store.take() {
            let who = ask.member.and_then(|k| self.loaded.entities.iter().find(|e| e.companion.is_some() && self.member_of_uid(e.uid) == Some(k))).map_or(Who::HERO, |e| e.who());
            self.inv.close();
            (self.inv.open, self.inv.second, self.inv.store) = (Some(who), Some(Second::Store), (ask.name, ask.title));
            self.inv.sel = Some((Side::Second, 0));
            self.audio.play(&self.project.config.sfx.open_container);
        }
        if let Some((uid, who)) = self.inv.pending_loot.take() {
            self.inv.close();
            (self.inv.open, self.inv.second) = (Some(who), Some(Second::Container(uid)));
            self.inv.sel = Some((Side::Second, 0));
            self.audio.play(&self.project.config.sfx.open_container);
        }
        // (The member who looked into it is gone.)
        if self.looting() && self.who_index(self.inv.whose()).is_some_and(|i| !self.loaded.entities[i].active || self.loaded.entities[i].companion.is_none()) {
            self.inv.close();
        }
        if self.inv.is_open() {
            // (A member's, opened this very frame: its input is `update_companion_window`'s, from the next on.)
            if !self.companion_win_open() {
                self.window_input();
            }
            return (true, true);
        }
        // A hidden HUD: its buttons and the action bar can't be clicked (keys still work).
        let click = input::mouse_pressed(MouseButton::Left);
        if click && !self.hud.hidden && self.click_hud_button(input::mouse_pos()) {
            return (false, true);
        }
        // The action bar's entries (outside fights).
        self.action_bar_input(key_consumed, click)
    }

    /// The panel after `side` (Tab): beside a member's bag name by name, the hero's first.
    fn next_side(&mut self, side: Side) {
        let choices: Vec<Who> = self.bag_choices().into_iter().map(|(who, _)| who).collect();
        let next = self.inv.other().and_then(|o| choices.iter().position(|w| *w == o)).and_then(|n| choices.get(n + 1)).copied();
        let to = match side {
            Side::Gear => Side::Bag,
            Side::Bag => {
                if self.inv.other().is_some() {
                    self.inv.second = Some(Second::Bag(Who::HERO));
                }
                Side::Second
            }
            Side::Second => match next {
                Some(who) => return self.show_second(who),
                None if self.looting() => Side::Bag,
                None => Side::Gear,
            },
        };
        self.inv.sel = Some((to, 0));
    }

    /// The slot the arrow keys go to from slot `i` of `side`.
    fn moved_sel(&self, layout: &Layout, side: Side, i: usize) -> (Side, usize) {
        let pressed = |a| input::act_pressed(a);
        let (left, right, up, down) = (pressed(Act::Left), pressed(Act::Right), pressed(Act::Up), pressed(Act::Down));
        let Some(g) = layout.grid(side) else { return (side, i) };
        // (Row `row` of the bag beside the sheet: its first slot.)
        let bag = |row: usize| (Side::Bag, (row * layout.grid(Side::Bag).map_or(1, |b| b.cols)).min(layout.grid(Side::Bag).map_or(1, |b| b.slots.len().max(1)) - 1));
        if side == Side::Gear {
            // Around the figure: by position; right of the right column is the bag.
            let (col, row) = equip_cell(EquipSlot::ALL[i]);
            let last_worn = 1 + EquipSlot::WORN.len();
            let to = if row == WORN_ROW {
                // The worn row: left / right along it, up to the tool, right of its end the bag.
                if right && col == last_worn {
                    return bag(3);
                } else if right {
                    equip_at(col + 1, row)
                } else if left && col > 2 {
                    equip_at(col - 1, row)
                } else if up {
                    equip_at(0, 3)
                } else {
                    None
                }
            } else if right && col == 1 {
                return bag(row);
            } else if right {
                equip_at(1, row).or_else(|| equip_at(1, 2))
            } else if left && col == 1 {
                equip_at(0, row)
            } else if up {
                row.checked_sub(1).and_then(|r| equip_at(col, r))
            } else if down {
                equip_at(col, row + 1).or_else(|| equip_at(2, WORN_ROW))
            } else {
                None
            };
            return (side, to.unwrap_or(i));
        }
        // Hop from the bag to the character sheet at its left.
        if side == Side::Bag && left && i.is_multiple_of(g.cols) && layout.grid(Side::Gear).is_some() {
            if let Some(k) = equip_at(1, (i / g.cols).min(2)) {
                return (Side::Gear, k);
            }
        }
        let c = g.cols as i32;
        let j = i as i32 + i32::from(right) - i32::from(left) + c * (i32::from(down) - i32::from(up));
        (side, j.clamp(0, (g.slots.len() as i32 - 1).max(0)) as usize)
    }

    /// Input of the open window, whoever it is opened for.
    fn window_input(&mut self) {
        let looting = self.looting();
        let member = self.companion_win_open();
        let m = input::mouse_pos();
        let layout = self.layout();
        // ---- keyboard (C / I closes the hero's tab too: `update_window_tabs`)
        if input::act_pressed(Act::Cancel) || ((looting || member) && input::act_pressed(Act::Character)) {
            self.inv.close();
            return;
        }
        if looting && input::act_pressed(Act::TakeAll) {
            self.take_all();
        }
        if let Some((side, i)) = self.inv.sel {
            // (In the hero's own window Tab turns to the next tab.)
            if (looting && input::any_act_pressed(&[Act::NextTab, Act::PrevTab])) || (member && input::act_pressed(Act::NextTab)) {
                self.next_side(side);
            } else {
                self.inv.sel = Some(self.moved_sel(&layout, side, i));
            }
        }
        if let Some((side, i)) = self.inv.sel {
            if input::act_pressed(Act::Confirm) {
                // (What a member has no use for is handed over, in a fight on another's turn all but gear.)
                if side == Side::Bag && member && !self.member_has_use(i) {
                    self.move_between(side, i, None);
                } else {
                    self.activate(side, i, true);
                }
            } else if input::act_pressed(Act::Use) && side == Side::Bag {
                self.use_or_hold(i);
            } else if input::act_pressed(Act::TakeAll) && !looting && side != Side::Second {
                // T: attune to the item / end it.
                if let Some(item) = self.slot_stack(side, i).map(|s| s.item) {
                    self.toggle_attunement(self.inv.whose(), &item);
                }
            } else if input::act_pressed(Act::Drop) && side == Side::Bag {
                // G drops the stack, Shift+G a single item.
                let one = input::act_down(Act::Run);
                self.drop_slot(self.inv.whose(), i, one.then_some(1));
            }
        }
        // (Closed by what was used: a member's potion in a fight.)
        if !self.inv.is_open() {
            return;
        }

        // ---- mouse
        let hit = layout.hit(m);
        if input::mouse_pressed(MouseButton::Left) {
            if layout.close.contains(m) {
                self.inv.close();
                return;
            }
            if layout.take_all.is_some_and(|r| r.contains(m)) {
                self.take_all();
                return;
            }
            if layout.lead.is_some_and(|r| r.contains(m)) {
                self.toggle_lead();
                return;
            }
            if let Some((who, _)) = layout.tabs.iter().find(|(_, r)| r.contains(m)) {
                self.show_second(*who);
                self.audio.play(&self.project.config.sfx.open_container);
                return;
            }
            match hit {
                Some(at) => self.inv.drag.press(at, m),
                None if !layout.contains(m) => {
                    self.inv.close();
                    return;
                }
                None => {}
            }
        }
        match self.inv.drag.update(m, hit) {
            SlotEvent::Dropped { from, to: Some(to) } => {
                self.drop_on(from, to);
                self.inv.sel = Some(to);
            }
            // Dragging a stack out of the window drops it on the ground.
            SlotEvent::Dropped { from: (Side::Bag, i), to: None } if !layout.contains(m) => {
                self.drop_slot(self.inv.whose(), i, None);
            }
            SlotEvent::Dropped { .. } => {}
            SlotEvent::Clicked { at: (side, i), double } => {
                self.inv.sel = Some((side, i));
                self.activate(side, i, double);
            }
            SlotEvent::None => {}
        }
        if let Some((side, i)) = hit.filter(|_| input::mouse_pressed(MouseButton::Right)) {
            self.inv.sel = Some((side, i));
            match side {
                Side::Gear => {
                    self.unequip(self.inv.whose(), EquipSlot::ALL[i], None);
                }
                // (Beside a second bag: one of the stack goes over.)
                _ if self.inv.second.is_some() => {
                    self.move_between(side, i, Some(1));
                }
                _ => self.use_or_hold(i),
            }
        }
    }

    // ------------------------------------------------------------ said

    /// A companion's alignment (its stat block's, 0.42); None when it has none.
    pub(super) fn companion_alignment(&self, i: usize) -> Option<crate::alignment::Alignment> {
        self.stat_block(&self.loaded.entities[i]).map(|b| b.alignment).filter(|a| !a.is_unaligned())
    }

    /// `compwin=` for status: the member whose window is open, its bag in window order, then another member's bag beside it
    /// (`>NAME[bag]`; the hero's: nothing).
    pub(super) fn companion_win_status(&self) -> String {
        let Some(i) = self.comp_index() else { return "-".into() };
        let said = |who: Who| self.bag(who).into_iter().map(|s| format!("{}x{}", s.item, s.count)).collect::<Vec<_>>().join(",");
        let align = self.companion_alignment(i).map_or(String::new(), |a| format!(":{}", a.short()));
        let other = match self.inv.other() {
            Some(who) if !who.is_hero() => self.who_index(who).map_or(String::new(), |j| format!(">{}[{}]", self.loaded.entities[j].name, said(who))),
            _ => String::new(),
        };
        format!("{}{align}[{}]{other}", self.loaded.entities[i].name, said(self.inv.whose()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::screens_tests::{room, tick};
    use super::*;
    use crate::entity::{EntityKind, Facing};

    #[test]
    fn a_dropped_item_lands_beside_the_hero() {
        if let Err(e) = gfx::init_headless(640, 360) {
            assert!(std::env::var("RUSTPG_GPU_TESTS").map_or(true, |v| v != "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        gfx::time::set_fixed_step(Some(0.05));
        let mut g = room();
        let _in = g.put_in_place();
        let g = &mut g;
        // (Alone on the grass: Kit and the others out of the way.)
        for e in g.loaded.entities.iter_mut().filter(|e| e.kind == EntityKind::Character) {
            e.active = false;
        }
        let here = (12, 6);
        g.player_mut().pos = g.tile_spot(here);
        tick(g, &[]);
        let drop = |g: &mut Game, facing: Facing| {
            g.player_mut().facing = facing;
            assert_eq!(g.tile_of(g.player().pos), here);
            g.world.hero.inventory.add("apple", 1);
            let slot = g.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == "apple")).expect("an apple");
            assert!(g.drop_slot(Who::HERO, slot, None));
            let i = g.loaded.entities.iter().rposition(|e| e.kind == EntityKind::Item && e.active).expect("it lies there");
            let at = g.tile_of(g.loaded.entities[i].body.pos);
            // (Taken away again: the next one is a pile of its own.)
            let uid = g.loaded.entities[i].uid;
            g.loaded.entities.retain(|e| e.uid != uid);
            for l in g.world.maps.dropped.values_mut() {
                l.clear();
            }
            (at.0 - here.0, at.1 - here.1)
        };
        // In front, whichever way the hero looks (up landed on the hero's own tile: the feet stand at its bottom edge).
        for (f, at) in [(Facing::Up, (0, -1)), (Facing::Down, (0, 1)), (Facing::Left, (-1, 0)), (Facing::Right, (1, 0))] {
            assert_eq!(drop(g, f), at, "{f:?}");
        }
        // The tile in front shut: beside it; everything shut: the hero's own.
        let shut = |g: &mut Game, dx: i32, dy: i32| {
            let k = ((here.1 + dy) as u32 * g.loaded.map.width + (here.0 + dx) as u32) as usize;
            g.loaded.solid[k] = true;
        };
        shut(g, 0, -1);
        let at = drop(g, Facing::Up);
        assert!(at.1 == -1 && at.0.abs() == 1, "beside the one in front: {at:?}");
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)] {
            shut(g, dx, dy);
        }
        assert_eq!(drop(g, Facing::Up), (0, 1), "the last one free, behind");
        shut(g, 0, 1);
        assert_eq!(drop(g, Facing::Up), (0, 0), "none is free");
    }
}
