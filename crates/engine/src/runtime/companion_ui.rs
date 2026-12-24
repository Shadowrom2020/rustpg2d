//! The companion window: a companion's gear (paperdoll and equipment slots), its bag and the
//! player's inventory side by side. Opened by clicking a companion's HUD row, *Gear* in the
//! orders menu or `open_companion(name)`; it pauses the game like the inventory.
//!
//! Click a stack to hand it over / take it back (right-click: one), drag an item onto a gear slot
//! (or Enter on a bag item) to equip it, click a worn item to take it off; drag between all
//! three. With more members in the party a row of names above the right-hand panel shows another
//! member's bag there instead of the hero's inventory (0.44: handed over from member to member at
//! once). Under each bag what its owner carries against their own capacity. Tab switches the
//! panel (the right-hand one name by name), Esc closes. A click on the member's bag chooses an item (it is handed over by
//! dragging, one of a stack by a right-click; a click on the right-hand bag takes). A double-click or Enter on a bag item uses it as the hero uses the inventory
//! (`member_use.rs`: a pack is unpacked into this bag, a potion heals whom it picks), or puts it on. The bag is as big as
//! the hero's base inventory and grows with the backpack worn on the back (a full one stays on). In a fight, on the
//! member's own turn (C / I open its window then), a click on its bag chooses and a double-click or Enter uses the item
//! as its Utilize action (a potion its Bonus Action; `Game::member_use_item`).

use gfx::prelude::*;

use super::skin;

use super::input::{self, Act};
use super::ui::{panel, slot_grid, DragState, SlotEvent, PAD, SLOT};
use super::Game;
use crate::defs::EquipSlot;
use crate::inventory::{Inventory, ItemStack};
use crate::render::wrap_text;
use super::text::{draw_text, measure_text};

/// The bag's columns: four, more for a big bag (a backpack worn), so that it stays eight rows high.
fn bag_cols(n: usize) -> usize {
    n.div_ceil(8).max(4)
}
const PLAYER_COLS: usize = 6;
/// The gear slots: what it wears and holds (first column), then the worn magic items' slots
/// (second column).
const GEAR: [EquipSlot; 15] = [
    EquipSlot::Clothing,
    EquipSlot::Head,
    EquipSlot::Body,
    EquipSlot::Back,
    EquipSlot::Weapon,
    EquipSlot::Offhand,
    EquipSlot::Ammo,
    EquipSlot::Tool,
    EquipSlot::Neck,
    EquipSlot::Cloak,
    EquipSlot::Belt,
    EquipSlot::Feet,
    EquipSlot::Hands,
    EquipSlot::Ring,
    EquipSlot::Ring2,
];
/// How many gear slots are in the first column.
const GEAR_COL: usize = 8;
const SHEET_W: f32 = 380.0;
/// The width of the leader button.
const LEAD_W: f32 = 150.0;
/// The row of names above the right-hand panel (the hero, the other members), when the party has more than two.
const TABS_H: f32 = 30.0;
/// The line under a bag: what its owner carries.
const LOAD_H: f32 = 30.0;
const HINT: &str = "Double-click / {key:confirm} on a bag item: use or equip · Drag (right-click: one): give · Click on the right: take · {key:take_all}: attune · {key:next_tab}: next panel · {key:cancel}: close";
/// The hint on the member's own turn in a fight, when its bag's items are used (0.44).
const HINT_TURN: &str = "Double-click / {key:confirm}: use or equip · Drag: give / take · {key:next_tab}: next panel · {key:cancel}: close";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pane {
    Gear,
    Bag,
    /// The right-hand panel: the hero's inventory, or the bag of the other member chosen above it.
    Player,
}

/// Another party member whose bag the right-hand panel shows instead of the hero's inventory.
struct Other {
    /// Its runtime entity uid.
    uid: u32,
    /// Its carried items as slots (written back to it after every change, as the window's own member's).
    bag: Inventory,
}

/// The open companion window.
pub(super) struct CompanionWin {
    /// The companion (runtime entity uid).
    uid: u32,
    /// Its carried items as slots (written back to the entity after every change).
    bag: Inventory,
    sel: (Pane, usize),
    drag: DragState<Pane>,
    /// The right-hand panel shows this member's bag (None: the hero's inventory).
    other: Option<Other>,
}

/// The window's own member's bag and the right-hand panel's inventory (the hero's, or the other member's bag).
fn sides<'a>(w: &'a mut CompanionWin, hero: &'a mut Inventory) -> (&'a mut Inventory, &'a mut Inventory) {
    let right = match &mut w.other {
        Some(o) => &mut o.bag,
        None => hero,
    };
    (&mut w.bag, right)
}

struct Layout {
    window: Rect,
    gear: Vec<Rect>,
    bag: Vec<Rect>,
    player: Vec<Rect>,
    panels: [Rect; 3],
    close: Rect,
    detail: Rect,
    /// *Make leader* / *Take the lead back* (0.44).
    lead: Rect,
    /// The names above the right-hand panel (None = the hero), when there are others to choose.
    tabs: Vec<(Option<u32>, Rect)>,
}

impl Layout {
    fn hit(&self, p: Vec2) -> Option<(Pane, usize)> {
        [(Pane::Gear, &self.gear), (Pane::Bag, &self.bag), (Pane::Player, &self.player)].into_iter().find_map(|(pane, rs)| rs.iter().position(|r| r.contains(p)).map(|i| (pane, i)))
    }
    fn slots(&self, pane: Pane) -> &[Rect] {
        match pane {
            Pane::Gear => &self.gear,
            Pane::Bag => &self.bag,
            Pane::Player => &self.player,
        }
    }
}


impl Game {
    pub(super) fn companion_win_open(&self) -> bool {
        self.comp_win.is_some()
    }

    /// The companion window's entity index, if open (and the companion still here).
    fn comp_index(&self) -> Option<usize> {
        let uid = self.comp_win.as_ref()?.uid;
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// Opens the window for companion `i` (`Action::OpenCompanion`, HUD row, orders menu).
    pub(super) fn open_companion_window(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        if e.companion.is_none() {
            return;
        }
        let (uid, bag) = (e.uid, self.member_bag(i));
        self.inv.close();
        self.comp_win = Some(CompanionWin { uid, bag, sel: (Pane::Bag, 0), drag: DragState::default(), other: None });
        self.audio.play(&self.project.config.sfx.open_container);
    }


    /// Whether companion `i` may wear gear (`CharacterDef::gear_locked`).
    fn wears_gear(&self, i: usize) -> bool {
        !self.project.db.character(&self.loaded.entities[i].def).is_some_and(|d| d.gear_locked)
    }

    /// Party member `i`'s carried items as the window's slots.
    pub(super) fn member_bag(&self, i: usize) -> Inventory {
        let e = &self.loaded.entities[i];
        // (Its size, or more when it carries more than that: nothing is lost.)
        let mut bag = Inventory::new(self.bag_size(i).max(Self::slots_for(&self.world.hero.inventory, &e.inventory)));
        bag.set_limits(self.world.hero.inventory.limits());
        for s in &e.inventory {
            bag.add(&s.item, s.count);
        }
        bag
    }

    /// The entity index of the other member whose bag the right-hand panel shows (None: the hero's inventory there).
    fn other_index(&self) -> Option<usize> {
        let uid = self.comp_win.as_ref()?.other.as_ref()?.uid;
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// The inventory the right-hand panel shows.
    fn right_inv(&self) -> Option<&Inventory> {
        Some(match &self.comp_win.as_ref()?.other {
            Some(o) => &o.bag,
            None => &self.world.hero.inventory,
        })
    }

    /// Whose bag the right-hand panel may show: the hero (None), then every other party member on this map but the
    /// window's own, in the party's order; not the dead (a dead member's body is looted, not handed to) nor summoned
    /// creatures. Only the hero alone: no choice.
    fn bag_choices(&self) -> Vec<(Option<u32>, String)> {
        let Some(w) = &self.comp_win else { return Vec::new() };
        let hero = if self.world.player_name.is_empty() { crate::lang::tr_ui("Hero").into_owned() } else { self.world.player_name.clone() };
        let mut out = vec![(None, hero)];
        for (j, e) in self.loaded.entities.iter().enumerate() {
            if e.uid == w.uid || !e.active || !e.companion.as_ref().is_some_and(|l| !l.map.is_empty()) {
                continue;
            }
            out.push((Some(e.uid), self.display_name(j)));
        }
        out
    }

    /// The right-hand panel shows `who`'s bag (a member's runtime uid), or the hero's inventory (None).
    fn show_right(&mut self, who: Option<u32>) {
        let other = who.and_then(|uid| self.loaded.entities.iter().position(|e| e.uid == uid)).map(|j| Other { uid: self.loaded.entities[j].uid, bag: self.member_bag(j) });
        if let Some(w) = self.comp_win.as_mut() {
            w.other = other;
            w.sel = (Pane::Player, 0);
        }
    }

    /// Screen center of a name above the right-hand panel (automated play-throughs): "player" (or "hero") for the
    /// hero's inventory, else a member's name.
    pub fn bag_tab_pos(&self, name: &str) -> Option<Vec2> {
        self.comp_index()?;
        let want = if name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("hero") {
            None
        } else {
            Some(self.loaded.entities.iter().enumerate().find(|(j, e)| e.companion.is_some() && (e.name.eq_ignore_ascii_case(name) || self.display_name(*j).eq_ignore_ascii_case(name)))?.1.uid)
        };
        self.comp_layout().tabs.iter().find(|(who, _)| *who == want).map(|(_, r)| r.center())
    }

    /// Writes the window's bags back to their members (saved) and updates their fighting values.
    fn store_bag(&mut self, i: usize) {
        self.write_bag(i, false);
        if let Some(j) = self.other_index() {
            self.write_bag(j, true);
        }
    }

    /// Puts what `bag` holds into party member `i`'s own bag (saved; what it wears and holds counted again); a scroll or
    /// spell book it didn't carry before teaches it, as one handed over in its window does (`walking.rs`: what a member
    /// walked alone takes).
    pub(super) fn set_member_bag(&mut self, i: usize, bag: &Inventory) {
        let mut list: Vec<ItemStack> = Vec::new();
        for s in bag.slots.iter().flatten() {
            match list.iter_mut().find(|x| x.item == s.item) {
                Some(x) => x.count += s.count,
                None => list.push(s.clone()),
            }
        }
        let had = |item: &str| self.loaded.entities[i].inventory.iter().filter(|s| s.item == item).map(|s| s.count).sum::<u32>();
        let gained: Vec<String> = list.iter().filter(|s| s.count > had(&s.item)).map(|s| s.item.clone()).collect();
        self.loaded.entities[i].inventory = list;
        super::npc_items::apply_gear(&self.project.db, &mut self.loaded.entities[i]);
        self.persist_npc_items(i);
        for item in gained {
            self.companion_reads(i, &item);
        }
    }

    /// Writes the window's own member's bag (or, `other`, the right-hand panel's member's) back to member `i`.
    fn write_bag(&mut self, i: usize, other: bool) {
        let Some(w) = &self.comp_win else { return };
        let inv = match (&w.other, other) {
            (_, false) => &w.bag,
            (Some(o), true) => &o.bag,
            (None, true) => return,
        };
        let mut list: Vec<ItemStack> = Vec::new();
        for s in inv.slots.iter().flatten() {
            match list.iter_mut().find(|x| x.item == s.item) {
                Some(x) => x.count += s.count,
                None => list.push(s.clone()),
            }
        }
        // Items it didn't carry before (handed over now): a scroll or spell book teaches it.
        let had = |item: &str| self.loaded.entities[i].inventory.iter().filter(|s| s.item == item).map(|s| s.count).sum::<u32>();
        let gained: Vec<String> = list.iter().filter(|s| s.count > had(&s.item)).map(|s| s.item.clone()).collect();
        self.loaded.entities[i].inventory = list;
        super::npc_items::apply_gear(&self.project.db, &mut self.loaded.entities[i]);
        self.persist_npc_items(i);
        for item in gained {
            // (A scroll that is used up leaves the bag the window shows too.)
            if self.companion_reads(i, &item) {
                if let Some(w) = self.comp_win.as_mut() {
                    match (&mut w.other, other) {
                        (_, false) => w.bag.remove(&item, 1),
                        (Some(o), true) => o.bag.remove(&item, 1),
                        (None, true) => 0,
                    };
                }
            }
        }
    }

    fn pane_stack(&self, pane: Pane, k: usize) -> Option<ItemStack> {
        let i = self.comp_index()?;
        match pane {
            Pane::Gear => self.loaded.entities[i].equipment.get(*GEAR.get(k)?).cloned(),
            Pane::Bag => self.comp_win.as_ref()?.bag.slots.get(k).cloned().flatten(),
            Pane::Player => self.right_inv()?.slots.get(k).cloned().flatten(),
        }
    }

    /// Moves `count` (None = all) of a stack between the bag and the right-hand panel (the hero's inventory, or the
    /// other member's bag shown there).
    fn comp_move(&mut self, from: Pane, k: usize, count: Option<u32>) {
        let Some(i) = self.comp_index() else { return };
        if from == Pane::Gear {
            self.comp_unequip(k, Pane::Bag, None);
            return;
        }
        let Some(w) = self.comp_win.as_mut() else { return };
        let right_full = if w.other.is_some() { "Their bag is full" } else { "Inventory full" };
        let (bag, right) = sides(w, &mut self.world.hero.inventory);
        let (src, dst) = if from == Pane::Bag { (bag, right) } else { (right, bag) };
        let had = src.slots.get(k).is_some_and(|s| s.is_some());
        let moved = Inventory::transfer(src, k, dst, count);
        if had && moved == 0 {
            self.ui.toast(if from == Pane::Bag { right_full.into() } else { "Their bag is full".into() });
        } else if had {
            self.audio.play(&self.project.config.sfx.pickup);
        }
        self.store_bag(i);
    }

    /// Puts the item of `pane` slot `k` on the companion (into the slot it belongs in; a light
    /// weapon into the left hand when `left`); what it wore there goes into its bag (or back to the
    /// player when the bag is full), and so does what the other hand held when both are needed.
    fn comp_equip(&mut self, pane: Pane, k: usize, left: bool) {
        let Some(i) = self.comp_index() else { return };
        self.comp_keeping_room(i, |g| g.comp_equip_now(pane, k, left));
    }

    /// Runs a change of the window's member's gear; when the backpack it wears changed, its bag takes the backpack's
    /// size, and a change that would leave things nowhere (a backpack taken off while its slots hold things) is undone,
    /// as the hero's inventory does (`Game::keeping_room`).
    fn comp_keeping_room(&mut self, i: usize, change: impl FnOnce(&mut Self)) {
        let before_back = self.loaded.entities[i].equipment.item(EquipSlot::Back).map(str::to_string);
        let snap = (self.comp_win.as_ref().map(|w| (w.bag.clone(), w.other.as_ref().map(|o| o.bag.clone()))), self.world.hero.inventory.clone(), self.loaded.entities[i].equipment.clone());
        change(self);
        let Some(i) = self.comp_index() else { return };
        if self.loaded.entities[i].equipment.item(EquipSlot::Back).map(str::to_string) == before_back {
            return;
        }
        let cap = self.bag_size(i);
        let Some(w) = self.comp_win.as_mut() else { return };
        match w.bag.packed_to(cap) {
            Some(packed) => w.bag = packed,
            None => {
                if let Some((bag, other)) = snap.0 {
                    w.bag = bag;
                    if let (Some(o), Some(ob)) = (w.other.as_mut(), other) {
                        o.bag = ob;
                    }
                }
                self.world.hero.inventory = snap.1;
                self.loaded.entities[i].equipment = snap.2;
                self.ui.toast(crate::lang::tr_ui(super::member_use::MAKE_ROOM).into_owned());
            }
        }
        self.store_bag(i);
    }

    fn comp_equip_now(&mut self, pane: Pane, k: usize, left: bool) {
        let Some(i) = self.comp_index() else { return };
        let Some(stack) = self.pane_stack(pane, k) else { return };
        let Some(d) = self.project.db.item(&stack.item) else { return };
        let Some(mut slot) = self.project.db.slot_of(&stack.item) else {
            self.ui.toast("That can't be worn or held.".into());
            return;
        };
        if left && slot == EquipSlot::Weapon {
            if let Some(why) = crate::hands::left_hand_refusal(d) {
                let toast = why.replace("{}", &d.name);
                self.ui.toast(toast);
                return;
            }
            slot = EquipSlot::Offhand;
        }
        if !self.wears_gear(i) {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(format!("{name} can't wear gear."));
            return;
        }
        // A two-handed weapon and something in the left hand don't go together: the other one
        // goes into its bag first.
        if let Some(other) = crate::hands::hand_conflict(&self.project.db, &self.loaded.entities[i].equipment, &stack.item, slot) {
            if let Some(k) = GEAR.iter().position(|s| *s == other) {
                self.comp_unequip(k, Pane::Bag, None);
            }
            if self.loaded.entities[i].equipment.get(other).is_some() {
                return;
            }
        }
        let Some(w) = self.comp_win.as_mut() else { return };
        // (Ammunition goes in whole stacks: onto the same kind already in the slot, as much as fits.)
        let ammo = slot == EquipSlot::Ammo;
        let worn_ammo = self.loaded.entities[i].equipment.ammo.clone().filter(|q| ammo && q.item == stack.item && q.spent == stack.spent);
        let count = match &worn_ammo {
            Some(q) => Some(self.project.db.item(&stack.item).map_or(1, |d| d.max_stack.max(1)).saturating_sub(q.count).min(stack.count)),
            None if ammo => None,
            None => Some(1),
        };
        if count == Some(0) {
            return;
        }
        let taken = match pane {
            Pane::Bag => w.bag.take_from_slot(k, count),
            Pane::Player => sides(w, &mut self.world.hero.inventory).1.take_from_slot(k, count),
            Pane::Gear => None,
        };
        let Some(one) = taken else { return };
        if worn_ammo.is_some() {
            if let Some(q) = self.loaded.entities[i].equipment.ammo.as_mut() {
                q.count += one.count;
            }
            self.audio.play(&self.project.config.sfx.pickup);
            self.store_bag(i);
            return;
        }
        let old = self.loaded.entities[i].equipment.slot_mut(slot).replace(one);
        if let Some(old) = old {
            let w = self.comp_win.as_mut().expect("open");
            let left = w.bag.add(&old.item, old.count);
            if left > 0 {
                let back = self.world.hero.inventory.add(&old.item, left);
                if back > 0 {
                    // Nowhere to put it: on the ground at the player's feet.
                    let p = self.player.pos;
                    self.place_drop(&old.item, back, p);
                }
            }
        }
        self.audio.play(&self.project.config.sfx.pickup);
        self.store_bag(i);
    }

    /// Takes off what the companion wears in gear slot `k` into `to` (slot `at`, or anywhere); not a backpack whose
    /// slots hold things that don't fit without it.
    fn comp_unequip(&mut self, k: usize, to: Pane, at: Option<usize>) {
        let Some(i) = self.comp_index() else { return };
        self.comp_keeping_room(i, |g| g.comp_unequip_now(k, to, at));
    }

    fn comp_unequip_now(&mut self, k: usize, to: Pane, at: Option<usize>) {
        let Some(i) = self.comp_index() else { return };
        let Some(slot) = GEAR.get(k).copied() else { return };
        let Some(stack) = self.loaded.entities[i].equipment.get(slot).cloned() else { return };
        if !self.wears_gear(i) {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(format!("{name} keeps what it wears."));
            return;
        }
        let w = self.comp_win.as_mut().expect("open");
        let right_full = if w.other.is_some() { "Their bag is full" } else { "Inventory full" };
        let (bag, right) = sides(w, &mut self.world.hero.inventory);
        let dst = if to == Pane::Player { right } else { bag };
        let fits = match at {
            Some(j) if dst.slots.get(j).is_some_and(|s| s.is_none()) => {
                dst.slots[j] = Some(stack.clone());
                true
            }
            _ => dst.add(&stack.item, stack.count) == 0,
        };
        if !fits {
            self.ui.toast(if to == Pane::Player { right_full.into() } else { "Their bag is full".into() });
            return;
        }
        self.loaded.entities[i].equipment.slot_mut(slot).take();
        self.store_bag(i);
    }

    /// Click / Enter on a slot: a worn item goes into the bag, a stack to the other side.
    fn comp_activate(&mut self, pane: Pane, k: usize) {
        if self.pane_stack(pane, k).is_none() {
            return;
        }
        match pane {
            Pane::Gear => self.comp_unequip(k, Pane::Bag, None),
            Pane::Bag | Pane::Player => self.comp_move(pane, k, None),
        }
    }

    /// Whether the window shows the party member whose turn the player plays in a fight: its bag's items are used
    /// (0.44).
    fn comp_turn(&self) -> bool {
        self.comp_win.as_ref().is_some_and(|w| self.played_member() == Some(w.uid))
    }

    /// The member uses the item of its bag's slot `k`: on its turn in a fight ([`Game::member_use_item`]: the window
    /// closes when it did, a scroll's or a wand's spell is aimed next), outside fights as the hero uses the inventory
    /// ([`Game::member_use_outside`]: the window stays, showing what the bag holds now; it closes for a choice of whom
    /// to heal). Else says why not. Returns true (the window's input).
    fn comp_use(&mut self, k: usize) -> bool {
        let (Some(st), Some(w)) = (self.pane_stack(Pane::Bag, k), self.comp_win.as_ref()) else { return true };
        let uid = w.uid;
        if self.fight.is_some() {
            match self.member_use_item(super::turns::Who::Npc(uid), &st.item) {
                Ok(()) => self.comp_win = None,
                Err(why) => self.ui.toast(crate::lang::tr_ui(why).into_owned()),
            }
            return true;
        }
        if let Err(why) = self.member_use_outside(uid, &st.item) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
        if self.heal_picking() || self.lock_menu.is_some() || self.bar.list.is_some() {
            self.comp_win = None;
        }
        self.comp_refresh();
        true
    }

    /// The window's bags read again from their members (what a use took or gave since).
    fn comp_refresh(&mut self) {
        let Some(i) = self.comp_index() else { return };
        let bag = self.member_bag(i);
        let other = self.other_index().map(|j| self.member_bag(j));
        if let Some(w) = self.comp_win.as_mut() {
            w.bag = bag;
            if let (Some(o), Some(b)) = (w.other.as_mut(), other) {
                o.bag = b;
            }
        }
    }

    /// Whether the window's bags hold what their members carry (else something else changed those).
    fn comp_in_sync(&self) -> bool {
        let Some(w) = &self.comp_win else { return true };
        let same = |inv: &Inventory, j: Option<usize>| {
            let Some(j) = j else { return true };
            let mut held: Vec<(String, u32)> = Vec::new();
            for s in inv.slots.iter().flatten() {
                match held.iter_mut().find(|h| h.0 == s.item) {
                    Some(h) => h.1 += s.count,
                    None => held.push((s.item.clone(), s.count)),
                }
            }
            let carried = &self.loaded.entities[j].inventory;
            held.len() == carried.iter().filter(|s| s.count > 0).count() && held.iter().all(|(item, n)| carried.iter().filter(|s| s.item == *item).map(|s| s.count).sum::<u32>() == *n)
        };
        same(&w.bag, self.comp_index()) && w.other.as_ref().is_none_or(|o| same(&o.bag, self.other_index()))
    }

    /// Whether the item of the window's member's bag slot `k` is one to use (not gear: Enter puts that on).
    fn comp_usable(&self, k: usize) -> bool {
        let Some(st) = self.pane_stack(Pane::Bag, k) else { return false };
        let Some(d) = self.project.db.item(&st.item) else { return false };
        let casts = d.magic.as_ref().is_some_and(|m| !m.spells.is_empty());
        (d.consumable || !d.on_use.is_empty() || !d.teaches.is_empty() || casts || d.poison.is_some() || d.magic.as_ref().is_some_and(|m| !m.use_parts.is_empty())) && d.coin_cp == 0
    }

    /// Drag and drop between two slots.
    fn comp_drop(&mut self, from: (Pane, usize), to: (Pane, usize)) {
        if from == to {
            return;
        }
        let Some(i) = self.comp_index() else { return };
        match (from.0, to.0) {
            (Pane::Bag | Pane::Player, Pane::Gear) => {
                let slot = self.pane_stack(from.0, from.1).and_then(|s| self.project.db.slot_of(&s.item));
                let target = GEAR.get(to.1).copied();
                // (A weapon onto the left hand: equipping says why when it can't go there.)
                let left = target == Some(EquipSlot::Offhand) && slot == Some(EquipSlot::Weapon);
                if slot == target || left {
                    self.comp_equip(from.0, from.1, left);
                } else {
                    self.ui.toast(format!("That doesn't go in the {} slot", GEAR[to.1].label().to_lowercase()));
                }
            }
            (Pane::Gear, Pane::Bag | Pane::Player) => self.comp_unequip(from.1, to.0, Some(to.1)),
            (Pane::Gear, Pane::Gear) => {}
            (a, b) if a == b => {
                let (bag, right) = sides(self.comp_win.as_mut().expect("open"), &mut self.world.hero.inventory);
                let inv = if a == Pane::Bag { bag } else { right };
                inv.move_slot(from.1, to.1);
                self.store_bag(i);
            }
            (a, _) => {
                let (bag, right) = sides(self.comp_win.as_mut().expect("open"), &mut self.world.hero.inventory);
                let (src, dst) = if a == Pane::Bag { (bag, right) } else { (right, bag) };
                Inventory::transfer_to_slot(src, from.1, dst, to.1);
                self.store_bag(i);
            }
        }
    }

    fn comp_layout(&self) -> Layout {
        let (sw, sh) = (screen_width(), screen_height());
        let cap = self.right_inv().map_or(self.world.hero.inventory.capacity(), |inv| inv.capacity());
        let bag_n = self.comp_win.as_ref().map_or(self.project.config.inventory_size as usize, |w| w.bag.capacity());
        let (_, bag_size) = slot_grid(Vec2::ZERO, bag_n, bag_cols(bag_n));
        let (_, player_size) = slot_grid(Vec2::ZERO, cap, PLAYER_COLS);
        // (The names above the right-hand panel only when there is another member to choose.)
        let choices = self.bag_choices();
        let tabs_h = if choices.len() > 1 { TABS_H } else { 0.0 };
        let rows = GEAR_COL.max(GEAR.len() - GEAR_COL);
        let h = (40.0 + rows as f32 * 50.0 + 120.0).max(bag_size.y + LOAD_H).max(player_size.y + tabs_h + LOAD_H);
        let total = SHEET_W + 16.0 + bag_size.x + 16.0 + player_size.x;
        let x0 = ((sw - total) / 2.0).round();
        let top = ((sh - h - super::ui::detail_h() - 6.0) / 2.0).max(10.0).round();
        let gear: Vec<Rect> = (0..GEAR.len()).map(|k| if k < GEAR_COL { Rect::new(x0 + 124.0, top + 50.0 + k as f32 * 50.0, SLOT, SLOT) } else { Rect::new(x0 + 250.0, top + 50.0 + (k - GEAR_COL) as f32 * 50.0, SLOT, SLOT) }).collect();
        let bx = x0 + SHEET_W + 16.0;
        let (bag, _) = slot_grid(vec2(bx, top), bag_n, bag_cols(bag_n));
        let px = bx + bag_size.x + 16.0;
        let (player, _) = slot_grid(vec2(px, top + tabs_h), cap, PLAYER_COLS);
        let tab_w = if choices.is_empty() { 0.0 } else { ((player_size.x - 2.0 * PAD - 4.0 * (choices.len() as f32 - 1.0)) / choices.len() as f32).floor() };
        let tabs = if tabs_h > 0.0 { choices.iter().enumerate().map(|(n, (who, _))| (*who, Rect::new(px + PAD + n as f32 * (tab_w + 4.0), top + super::ui::TITLE_H - 2.0, tab_w, TABS_H - 4.0))).collect() } else { Vec::new() };
        let panels = [Rect::new(x0, top, SHEET_W, h), Rect::new(bx, top, bag_size.x, h), Rect::new(px, top, player_size.x, h)];
        let window = Rect::new(x0, top, total, h + 6.0 + super::ui::detail_h());
        // (Beside the health, armor class and weapon lines, at the sheet's right edge.)
        let stats_y = gear.iter().map(|r: &Rect| r.bottom()).fold(top + 200.0, f32::max) + 24.0;
        let lead = Rect::new(x0 + SHEET_W - PAD - LEAD_W, stats_y - 18.0, LEAD_W, 30.0);
        Layout { window, gear, bag, player, panels, close: Rect::new(px + player_size.x - 30.0, top + 8.0, 22.0, 22.0), detail: Rect::new(x0, top + h + 6.0, total, super::ui::detail_h()), lead, tabs }
    }

    /// Screen center of a slot for automated play-throughs: "gear", "bag" or "player".
    pub(super) fn comp_slot_pos(&self, side: &str, k: usize) -> Option<Vec2> {
        self.comp_win.as_ref()?;
        let l = self.comp_layout();
        let pane = match side {
            "gear" | "equip" => Pane::Gear,
            "bag" | "companion" | "chest" => Pane::Bag,
            _ => Pane::Player,
        };
        l.slots(pane).get(k).map(|r| r.center())
    }

    /// Screen center of the leader button of the open window (automated play-throughs).
    pub fn lead_button_pos(&self) -> Option<Vec2> {
        self.comp_index()?;
        Some(self.comp_layout().lead.center())
    }

    /// The leader button: the member in the window leads, or (it leads already) the hero takes the lead back.
    fn comp_toggle_lead(&mut self) {
        let Some(i) = self.comp_index() else { return };
        let uid = self.loaded.entities[i].uid;
        let leads = self.leader_uid() == Some(uid);
        if self.set_leader_uid(if leads { None } else { Some(uid) }) {
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// Input of the open window. Returns true while open (it takes all input).
    pub(super) fn update_companion_window(&mut self) -> bool {
        // Opened by an event (`open_companion`) once it is over.
        if let Some(uid) = self.pending_companion.take() {
            if let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid && e.active) {
                self.open_companion_window(i);
            }
        }
        if self.comp_win.is_none() {
            return false;
        }
        if self.comp_index().is_none() {
            self.comp_win = None;
            return false;
        }
        // (The other member in the right-hand panel left the party, or died: the hero's inventory there again.)
        let other = self.comp_win.as_ref().and_then(|w| w.other.as_ref().map(|o| o.uid));
        if other.is_some() && !self.bag_choices().iter().any(|(who, _)| *who == other) {
            if let Some(w) = self.comp_win.as_mut() {
                w.other = None;
            }
        }
        // (What changed a bag from outside since, an item's *Give item* run after its use: the window shows it.)
        if !self.comp_in_sync() {
            self.comp_refresh();
        }
        let l = self.comp_layout();
        let m = input::mouse_pos();
        if input::act_pressed(Act::Cancel) || input::act_pressed(Act::Character) {
            self.comp_win = None;
            return true;
        }
        // ---- keyboard
        let (mut pane, mut k) = self.comp_win.as_ref().map(|w| w.sel).expect("open");
        if input::any_act_pressed(&[Act::NextTab]) {
            // (The right-hand panel name by name: the hero's inventory, then each other member's bag.)
            let choices: Vec<Option<u32>> = self.bag_choices().into_iter().map(|(who, _)| who).collect();
            let shown = self.comp_win.as_ref().and_then(|w| w.other.as_ref().map(|o| o.uid));
            let next = choices.iter().position(|who| *who == shown).and_then(|n| choices.get(n + 1)).copied();
            match (pane, next) {
                (Pane::Gear, _) => pane = Pane::Bag,
                (Pane::Bag, _) => {
                    pane = Pane::Player;
                    if shown.is_some() {
                        self.show_right(None);
                    }
                }
                (Pane::Player, Some(who)) => self.show_right(who),
                (Pane::Player, None) => pane = Pane::Gear,
            }
            k = 0;
        }
        let cols = match pane {
            Pane::Gear => 1,
            Pane::Bag => bag_cols(self.comp_win.as_ref().map_or(1, |w| w.bag.capacity())),
            Pane::Player => PLAYER_COLS,
        } as i32;
        let n = l.slots(pane).len() as i32;
        let mut j = k as i32;
        if input::act_pressed(Act::Left) {
            j -= 1;
        }
        if input::act_pressed(Act::Right) {
            j += 1;
        }
        if input::act_pressed(Act::Up) {
            j -= cols;
        }
        if input::act_pressed(Act::Down) {
            j += cols;
        }
        k = j.clamp(0, (n - 1).max(0)) as usize;
        if let Some(w) = self.comp_win.as_mut() {
            w.sel = (pane, k);
        }
        if input::act_pressed(Act::TakeAll) && pane == Pane::Gear {
            // T on a worn magic item: the companion attunes to it / ends it.
            if let (Some(st), Some(i)) = (self.pane_stack(pane, k), self.comp_index()) {
                let uid = self.loaded.entities[i].uid;
                self.toggle_attunement(super::turns::Who::Npc(uid), &st.item);
            }
        }
        if input::act_pressed(Act::Confirm) {
            // Enter on a bag item that can be worn equips it; else it moves over (on the member's turn in a fight: it
            // uses it).
            let wearable = pane == Pane::Bag && self.pane_stack(pane, k).and_then(|s| self.project.db.slot_of(&s.item)).is_some();
            let casts = pane == Pane::Bag && self.pane_stack(pane, k).and_then(|s| self.project.db.item(&s.item)?.magic.clone()).is_some_and(|m| !m.spells.is_empty());
            if wearable && !casts {
                // ({key:run} held: a weapon into the left hand.)
                self.comp_equip(pane, k, input::act_down(Act::Run));
            } else if pane == Pane::Bag && (self.comp_turn() || (self.fight.is_none() && self.comp_usable(k))) {
                return self.comp_use(k);
            } else {
                self.comp_activate(pane, k);
            }
        }
        // ---- mouse
        let (click, rclick) = (input::mouse_pressed(MouseButton::Left), input::mouse_pressed(MouseButton::Right));
        let hit = l.hit(m);
        if click {
            if l.close.contains(m) {
                self.comp_win = None;
                return true;
            }
            if l.lead.contains(m) {
                self.comp_toggle_lead();
                return true;
            }
            if let Some((who, _)) = l.tabs.iter().find(|(_, r)| r.contains(m)) {
                self.show_right(*who);
                self.audio.play(&self.project.config.sfx.open_container);
                return true;
            }
            match hit {
                Some(at) => {
                    if let Some(w) = self.comp_win.as_mut() {
                        w.drag.press(at, m);
                    }
                }
                None if !l.window.contains(m) => {
                    self.comp_win = None;
                    return true;
                }
                None => {}
            }
        }
        let event = self.comp_win.as_mut().map_or(SlotEvent::None, |w| w.drag.update(m, hit));
        match event {
            SlotEvent::Dropped { from, to: Some(to) } => {
                self.comp_drop(from, to);
                if let Some(w) = self.comp_win.as_mut() {
                    w.sel = to;
                }
            }
            SlotEvent::Dropped { .. } => {}
            SlotEvent::Clicked { at: (p, s), double } => {
                if let Some(w) = self.comp_win.as_mut() {
                    w.sel = (p, s);
                }
                // (A click on the member's own bag chooses, a double-click uses or equips, as in the hero's inventory;
                // things are handed over by dragging, one of a stack by a right-click. Until 0.44.0-beta.1 a click
                // outside the member's turn gave the stack to the hero, so the mouse could never use anything.)
                if p == Pane::Bag {
                    let wearable = self.pane_stack(p, s).and_then(|st| self.project.db.slot_of(&st.item)).is_some();
                    if double && wearable {
                        self.comp_equip(p, s, false);
                    } else if double {
                        return self.comp_use(s);
                    }
                } else {
                    self.comp_activate(p, s);
                }
            }
            SlotEvent::None => {}
        }
        if rclick {
            if let Some((p, s)) = hit {
                if let Some(w) = self.comp_win.as_mut() {
                    w.sel = (p, s);
                }
                if p == Pane::Gear {
                    self.comp_unequip(s, Pane::Bag, None);
                } else {
                    self.comp_move(p, s, Some(1));
                }
            }
        }
        true
    }

    pub(super) fn draw_companion_window(&self) {
        let (Some(w), Some(i)) = (&self.comp_win, self.comp_index()) else { return };
        let l = self.comp_layout();
        let m = input::mouse_pos();
        let hover = l.hit(m);
        let dragging = w.drag.dragging();
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        let e = &self.loaded.entities[i];
        let name = self.entity_display_name(e.uid).unwrap_or_else(|| e.name.clone());
        // (Its alignment beside its name, as the hero's sheet has the hero's: none when unaligned.)
        let who = match self.companion_alignment(i) {
            Some(a) => format!("{name}  -  {}", a.shown()),
            None => name.clone(),
        };
        let other = self.other_index();
        let right = self.right_inv().unwrap_or(&self.world.hero.inventory);
        let right_title = match other {
            Some(j) => crate::lang::tr_ui(&format!("{}'s bag", self.display_name(j))).into_owned(),
            None => crate::lang::tr_ui(&format!("Inventory  {}/{}", self.world.hero.inventory.used_slots(), self.world.hero.inventory.capacity())).into_owned(),
        };
        let titles = [who, format!("{}  {}/{}", crate::lang::tr_ui(&format!("{name}'s bag")), w.bag.used_slots(), self.bag_size(i)), right_title];
        for (k, (p, t)) in l.panels.iter().zip(&titles).enumerate() {
            panel(p.x, p.y, p.w, p.h);
            // (Smaller, then cut, when wider than its panel; the last one has the close button.)
            let room = p.w - 2.0 * PAD - if k + 1 == l.panels.len() { 30.0 } else { 0.0 };
            let size = super::text::fit_size(t, 24.0, room, 16.0);
            super::text::draw_plain(&super::text::fit_plain(t, size, room), p.x + PAD, p.y + 28.0, size, skin::highlight());
        }
        // The companion as dressed now, its HP, defense and weapon.
        let pr = Rect::new(l.panels[0].x + PAD, l.panels[0].y + 50.0, 96.0, 150.0);
        draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color::new(0.0, 0.0, 0.0, 0.3));
        if e.appearance.has_look() {
            let (fw, fh) = self.character_frame_size(&e.appearance);
            let s = ((pr.w - 8.0) / fw).min((pr.h - 8.0) / fh);
            let (dw, dh) = (fw * s, fh * s);
            let gear = self.character_gear(super::paperdoll::shown_equipment(e), &e.carrying, None);
            self.draw_character_in(&e.appearance, &gear, Rect::new(pr.x + (pr.w - dw) / 2.0, pr.bottom() - 4.0 - dh, dw, dh));
        }
        let locked = !self.wears_gear(i);
        for (k, r) in l.gear.iter().enumerate() {
            let key = (Pane::Gear, k);
            self.comp_slot_frame(r, hover == Some(key), w.sel == key);
            let slot = GEAR[k];
            // (Smaller, then cut, when it would reach the panel's edge: "Second ring".)
            let label = crate::lang::tr_ui(slot.label());
            let room = l.panels[0].right() - skin::inset().max(PAD) - (r.x + r.w + 6.0);
            let size = super::text::fit_size(&label, 16.0, room, 11.0);
            super::text::draw_plain(&super::text::fit_plain(&label, size, room), r.x + r.w + 6.0, r.y + 18.0, size, skin::dim());
            match e.equipment.get(slot).and_then(|s| self.project.db.item(&s.item)) {
                Some(d) => {
                    let tint = if dragging == Some(key) { Color::new(1.0, 1.0, 1.0, 0.3) } else { WHITE };
                    self.assets.draw_icon_in(&d.icon, Rect::new(r.x + 8.0, r.y + 8.0, 32.0, 32.0), tint);
                    if self.attuned_of(super::turns::Who::Npc(e.uid)).contains(&d.id) {
                        draw_circle(r.x + r.w - 6.0, r.y + 6.0, 3.5, skin::highlight());
                    }
                    for (n, line) in wrap_text(&d.name, 14, 70.0).iter().take(2).enumerate() {
                        draw_text(line, r.x + r.w + 6.0, r.y + 33.0 + n as f32 * 12.0, 14.0, skin::normal());
                    }
                }
                None => {
                    draw_text(if locked { "-" } else { "empty" }, r.x + r.w + 6.0, r.y + 35.0, 14.0, skin::disabled());
                }
            }
        }
        let wpn = e.weapon.as_ref().map_or("none".to_string(), |w| w.damage_dice());
        let ac = self.who_ac(super::turns::Who::Npc(e.uid));
        let mut stats = vec![(format!("Health  {} / {}", e.hp, e.max_hp), e.hp.to_string()), (format!("Armor class {}", ac), ac.to_string()), (format!("Weapon  {wpn}"), wpn.clone())];
        // (Its magical contagions once they show, as the hero's badge on the HUD: 0.44.)
        let sick = self.member_sick_with(e.uid).join(", ");
        if !sick.is_empty() {
            stats.push((crate::lang::tr_ui("Contagion  {}").replacen("{}", &sick, 1), sick));
        }
        let sy = l.gear.iter().map(|r| r.bottom()).fold(pr.bottom(), f32::max) + 24.0;
        // (Labels and values in two columns.)
        let texts: Vec<String> = stats.iter().map(|(t, _)| crate::lang::tr_ui(t).into_owned()).collect();
        let split: Vec<Option<(&str, &str)>> = texts.iter().zip(&stats).map(|(t, (_, v))| super::text::split_label(t, v)).collect();
        let col = split.iter().flatten().map(|(l, _)| super::text::measure_plain(l, 18.0).width).fold(0.0, f32::max) + 12.0;
        let x = l.panels[0].x + PAD;
        for (n, (t, sp)) in texts.iter().zip(&split).enumerate() {
            let y = sy + n as f32 * 20.0;
            match sp {
                Some((label, value)) => {
                    super::text::draw_plain(label, x, y, 18.0, skin::dim());
                    super::text::draw_plain(value, x + col, y, 18.0, skin::normal());
                }
                None => {
                    super::text::draw_plain(t, x, y, 18.0, skin::normal());
                }
            }
        }
        if locked {
            draw_text("Can't wear gear", l.panels[0].x + PAD, sy + stats.len() as f32 * 20.0 + 4.0, 16.0, skin::disabled());
        }
        // The leader button (outside fights the leader's checks are the party's).
        {
            let b = l.lead;
            let hot = b.contains(m);
            if !skin::button_picture(b, hot) {
                draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot, if hot { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.3, 0.24, 0.1, 0.9) }));
                draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(0.8));
            }
            let leads = self.leader_uid() == Some(e.uid);
            let t = crate::lang::tr_ui(if leads { "Take the lead back" } else { "Make leader" });
            let size = super::text::fit_size(&t, 17.0, b.w - 12.0, 12.0);
            let t = super::text::fit_plain(&t, size, b.w - 12.0);
            let tw = super::text::measure_plain(&t, size).width;
            super::text::draw_plain(&t, b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + size * 0.35, size, skin::normal());
        }
        // Whose bag the right-hand panel shows: the hero's inventory or another member's.
        let choices = self.bag_choices();
        let shown = w.other.as_ref().map(|o| o.uid);
        for (who, b) in &l.tabs {
            let hot = b.contains(m);
            let on = *who == shown;
            if !skin::button_picture(*b, hot || on) {
                draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot || on, if on { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.3, 0.24, 0.1, 0.9) }));
                draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(if on { 0.8 } else { 0.4 }));
            }
            let t = choices.iter().find(|(c, _)| c == who).map_or("", |(_, n)| n.as_str());
            let size = super::text::fit_size(t, 15.0, b.w - 8.0, 11.0);
            let t = super::text::fit_plain(t, size, b.w - 8.0);
            let tw = super::text::measure_plain(&t, size).width;
            super::text::draw_plain(&t, b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + size * 0.35, size, if on { skin::highlight() } else { skin::normal() });
        }
        // Under each bag what its owner carries against their own capacity, as the hero's sheet says it.
        let hero_load = || {
            let carried = self.carried_weight();
            let str_score = self.world.abilities.score(crate::srd::Ability::Str);
            (carried, crate::srd::survival::capacity(str_score), crate::srd::survival::Load::of(carried, str_score))
        };
        let loads = [(l.panels[1], self.member_load(i)), (l.panels[2], other.map_or_else(hero_load, |j| self.member_load(j)))];
        for (p, (carried, cap, load)) in loads {
            let y = p.bottom() - 12.0;
            let label = crate::lang::tr_ui("Carried");
            let value = format!("{} / {}", crate::lang::pounds_number(carried.round()), crate::lang::pounds(cap as i64 as f32));
            let room = p.w - 2.0 * PAD;
            let vw = super::text::measure_plain(&value, 17.0).width;
            super::text::draw_plain(&super::text::fit_plain(&label, 15.0, (room - vw - 8.0).max(20.0)), p.x + PAD, y, 15.0, skin::dim());
            let warn = load != crate::srd::survival::Load::Light;
            super::text::draw_plain(&value, p.right() - PAD - vw, y, 17.0, if warn { skin::highlight() } else { skin::normal() });
        }
        for (pane, rects, inv) in [(Pane::Bag, &l.bag, &w.bag), (Pane::Player, &l.player, right)] {
            for (k, r) in rects.iter().enumerate() {
                let key = (pane, k);
                self.comp_slot_frame(r, hover == Some(key), w.sel == key);
                let Some(s) = inv.slots.get(k).cloned().flatten() else { continue };
                let tint = if dragging == Some(key) { Color::new(1.0, 1.0, 1.0, 0.3) } else { WHITE };
                if let Some(d) = self.project.db.item(&s.item) {
                    self.assets.draw_icon_in(&d.icon, Rect::new(r.x + 8.0, r.y + 8.0, 32.0, 32.0), tint);
                }
                if s.count > 1 {
                    let t = s.count.to_string();
                    let tw = measure_text(&t, None, 18, 1.0).width;
                    draw_text(&t, r.right() - tw - 3.0, r.bottom() - 4.0, 18.0, skin::normal());
                }
            }
        }
        let c = l.close;
        draw_text("x", c.x + 6.0, c.y + 17.0, 24.0, if c.contains(m) { skin::normal() } else { skin::disabled() });
        // Details of the hovered / selected stack (count and stats like the inventory's) and the help line.
        let focus = hover.unwrap_or(w.sel);
        let stack = self.pane_stack(focus.0, focus.1);
        let hint = if self.comp_turn() { HINT_TURN } else { HINT };
        super::ui::draw_item_detail(&self.project.db, l.detail, PAD, stack.as_ref(), hint, &self.world.hero.attuned, &self.scrolls);
        if let Some((p, s)) = dragging {
            if let Some(def) = self.pane_stack(p, s).and_then(|s| self.project.db.item(&s.item)) {
                self.assets.draw_icon_in(&def.icon, Rect::new(m.x - 16.0, m.y - 16.0, 32.0, 32.0), WHITE);
            }
        }
    }

    fn comp_slot_frame(&self, r: &Rect, hover: bool, selected: bool) {
        draw_rectangle(r.x, r.y, r.w, r.h, if hover { Color::new(1.0, 1.0, 1.0, 0.16) } else { Color::new(0.0, 0.0, 0.0, 0.35) });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if selected { 3.0 } else { 1.0 }, if selected { skin::highlight() } else { skin::line(0.35) });
    }

    /// `status()`: the companion whose window is open, its bag in window order.
    /// A companion's alignment (its stat block's, 0.42); None when it has none.
    pub(super) fn companion_alignment(&self, i: usize) -> Option<crate::alignment::Alignment> {
        self.stat_block(&self.loaded.entities[i]).map(|b| b.alignment).filter(|a| !a.is_unaligned())
    }

    pub(super) fn companion_win_status(&self) -> String {
        match (&self.comp_win, self.comp_index()) {
            (Some(w), Some(i)) => {
                let said = |inv: &Inventory| inv.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect::<Vec<_>>().join(",");
                let align = self.companion_alignment(i).map_or(String::new(), |a| format!(":{}", a.short()));
                // (Another member's bag in the right-hand panel: `>NAME[bag]`.)
                let other = match (&w.other, self.other_index()) {
                    (Some(o), Some(j)) => format!(">{}[{}]", self.loaded.entities[j].name, said(&o.bag)),
                    _ => String::new(),
                };
                format!("{}{align}[{}]{other}", self.loaded.entities[i].name, said(&w.bag))
            }
            _ => "-".into(),
        }
    }
}
