//! A party member is a character of its own outside fights too (0.44): it uses what is in its own bag as the hero
//! uses the inventory (from its window, or from the action bar's Use list while it is the one who acts,
//! [`Game::actor`]): a wand's or a staff's spell, a scroll or a spell book, a key on the lock in front of it, a healing
//! item on whom it picks (the hero among them), an item's *on use* triggers. What those give or take (a pack unpacked:
//! *Give item*) goes into and out of its own bag (`ActionCtx::subject`). (What it carries: `things.rs`.)

use super::healing::HealSource;
use super::turns::Who;
use super::Game;
use crate::defs::EquipSlot;
use crate::events::runner::ActionCtx;
use crate::events::GameEvent;

impl Game {
    // ------------------------------------------------------------------ given

    /// What the one who acts gets (a gathering's yield, a harvest, a catch): the hero's into the inventory, a member's into
    /// its own bag; what doesn't fit is put down at its feet ("Inventory full").
    pub(super) fn actor_gets(&mut self, item: &str, n: u32) {
        let left = match self.walked() {
            Some(i) => self.member_takes(i, crate::inventory::ItemStack::new(item, n)),
            None => {
                let left = self.world.give_item(item, n);
                if left < n {
                    crate::events::runner::ActionHost::item_given(self, item, n - left, 0);
                }
                if left > 0 {
                    self.ui.toast("Inventory full".into());
                }
                left
            }
        };
        if left > 0 {
            let p = self.walked_body().pos;
            self.place_drop(item, left, p);
        }
    }

    /// *Give item* to party member `uid` (an item it used gives things, `ActionCtx::subject`): into its own bag, what fits;
    /// what doesn't is lost, as the hero's inventory does (`Game::item_given`). Coins go into the party's purse.
    pub(super) fn give_member(&mut self, uid: u32, item: &str, count: u32) {
        let (i, lost) = self.give_member_quiet(uid, item, count);
        match i {
            Some(i) if count > lost => {
                self.audio.play(&self.project.config.sfx.pickup);
                let name = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name).to_string());
                let what = if count - lost > 1 { format!("{name} x{}", count - lost) } else { name.clone() };
                let who = self.display_name(i);
                self.ui.toast(crate::lang::tr_ui("{} takes {}.").replacen("{}", &who, 1).replacen("{}", &what, 1));
            }
            Some(_) => {}
            None => crate::events::runner::ActionHost::item_given(self, item, count - lost, 0),
        }
        if lost > 0 {
            self.say_lost(item, lost);
        }
    }

    /// [`Game::give_member`] without its toasts: party member `uid`'s entity index (None: given to the hero, coins into
    /// the purse) and how many were lost.
    pub(super) fn give_member_quiet(&mut self, uid: u32, item: &str, count: u32) -> (Option<usize>, u32) {
        let Some(i) = self.uid_index(uid).filter(|&i| self.loaded.entities[i].companion.is_some() && self.world.coin_worth(item).is_none()) else {
            return (None, self.world.give_item(item, count));
        };
        (Some(i), self.bag_add(Who::Npc(uid), crate::inventory::ItemStack::new(item, count)))
    }

    /// "Inventory full: Rope x2 lost", in the player's language.
    pub(super) fn say_lost(&mut self, item: &str, lost: u32) {
        let name = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name).to_string());
        self.ui.toast(crate::lang::tr_ui(&format!("Inventory full: {name} x{lost} lost")).into_owned());
    }

    /// *Give item* of an item used (its *on use* event, `ActionCtx::item`): given without a line each, said at the
    /// frame's end in one ([`Game::say_unpacked`]: a pack's seven things make one toast, not seven).
    pub(super) fn give_unpacked(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        let (who, lost) = match ctx.subject.member() {
            Some(uid) => (Some(uid), self.give_member_quiet(uid, item, count).1),
            None => (None, self.world.give_item(item, count)),
        };
        if lost > 0 {
            self.say_lost(item, lost);
        }
        if count > lost {
            self.unpacked.push((ctx.item.clone(), who, item.to_string(), count - lost));
        }
    }

    /// Says what items used gave this frame: one thing as before ("Got Rope", "Fenwick takes Rope."), several in one
    /// line ("You unpack the Scholar's Pack: 7 items.", "Fenwick unpacks the Scholar's Pack: 7 items.").
    pub(super) fn say_unpacked(&mut self) {
        if self.unpacked.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.unpacked);
        // (The pack used, who unpacked it, what came out.)
        type Gifts = Vec<(String, u32)>;
        let mut groups: Vec<(String, Option<u32>, Gifts)> = Vec::new();
        for (used, who, item, n) in all {
            match groups.iter_mut().find(|g| g.0 == used && g.1 == who) {
                Some(g) => g.2.push((item, n)),
                None => groups.push((used, who, vec![(item, n)])),
            }
        }
        self.audio.play(&self.project.config.sfx.pickup);
        for (used, who, gifts) in groups {
            let name_of = |id: &str| self.project.db.item(id).map_or(id.to_string(), |d| crate::lang::tr(&d.name).to_string());
            let member = who.and_then(|uid| self.uid_index(uid)).map(|i| self.display_name(i));
            if let [(item, n)] = gifts.as_slice() {
                let what = if *n > 1 { format!("{} x{n}", name_of(item)) } else { name_of(item) };
                let line = match &member {
                    Some(m) => crate::lang::tr_ui("{} takes {}.").replacen("{}", m, 1).replacen("{}", &what, 1),
                    None => crate::lang::tr_ui("Got {}").replacen("{}", &what, 1),
                };
                self.ui.toast(line);
                continue;
            }
            let (pack, n) = (name_of(&used), gifts.len().to_string());
            // (Translated whole: a language may put the values in another order.)
            let line = match &member {
                Some(m) => crate::lang::tr_ui(&format!("{m} unpacks the {pack}: {n} items.")).into_owned(),
                None => crate::lang::tr_ui(&format!("You unpack the {pack}: {n} items.")).into_owned(),
            };
            self.ui.toast(line);
        }
    }

    // ------------------------------------------------------------------ using

    /// Party member `uid` uses `item` from its own bag: outside a fight as the hero uses the inventory (`use_item`); in a
    /// fight on its turn ([`Game::member_use_item`]). Why not, when it can't.
    pub(super) fn member_use_outside(&mut self, uid: u32, item: &str) -> Result<(), &'static str> {
        let who = Who::Npc(uid);
        if self.fight.is_some() {
            return self.member_use_item(who, item);
        }
        let i = self.uid_index(uid).filter(|&i| self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].active).ok_or("Nothing happens")?;
        if self.bag_count(who, item) == 0 {
            return Err("You don't have it");
        }
        // Script hook: a use can be stopped (the same as the hero's).
        if self.hooked("item_use") {
            let m = self.hook("item_use", crate::hooks::map([("item", item.into()), ("cancel", false.into()), ("user", self.who_key(who).into())]));
            if crate::hooks::flag(&m, "cancel") {
                return Ok(());
            }
        }
        let d = self.project.db.item(item).cloned().ok_or("No such item")?;
        // An item that casts spells (a wand, a staff): its spell, with charges.
        if d.magic.as_ref().is_some_and(|m| !m.spells.is_empty()) {
            return self.cast_from_item_by(who, item);
        }
        // Gear: put on (what stops it is said as the hero's).
        if self.project.db.slot_of(item).is_some() {
            self.equip_item(who, item);
            return Ok(());
        }
        // Scrolls and spell books: a wizard copies the spell, another caster whose list has it casts it once.
        if !d.teaches.is_empty() {
            if self.read_scroll_by(who, &d.teaches, d.consumable) && d.consumable {
                self.bag_take(who, item, 1);
            }
            return Ok(());
        }
        // (A poison that coats its own weapon or ammunition.)
        if self.coat_with(who, item) {
            return Ok(());
        }
        // (Seeds: planted on the plot in front of it, when it is the one walked.)
        if self.actor() == who && self.project.db.item(item).is_some_and(|d| d.crop.is_some()) && self.plant_on_facing(item, who) {
            return Ok(());
        }
        // The right key on the locked thing in front of it (it is the one walked).
        if self.actor() == who {
            if let Some(f) = self.facing_entity() {
                if self.active_lock(f).is_some_and(|l| l.key == item) {
                    if self.try_unlock(f, Some(item)) && self.loaded.entities[f].active {
                        self.try_open_container(f);
                    }
                    return Ok(());
                }
            }
        }
        // A healing item: whom (the hero among them), else on itself.
        if self.start_heal_pick_by(who, HealSource::Item(item.to_string())) {
            return Ok(());
        }
        self.member_use_now(i, item)
    }

    /// Party member `i` uses `item` of its bag on itself: its magic's own effect, the thing in front of it (it is the one
    /// walked), the item's *on use* triggers (with it as "self"; what they give into its bag); used up when consumable.
    pub(super) fn member_use_now(&mut self, i: usize, item: &str) -> Result<(), &'static str> {
        let uid = self.loaded.entities[i].uid;
        let who = Who::Npc(uid);
        let anim = self.project.db.item(item).map(|d| d.use_anim.clone()).unwrap_or_default();
        let consumable = self.project.db.item(item).is_some_and(|d| d.consumable);
        // (Used up first: a pack's things go into the slot it leaves.)
        let own = self.project.db.item(item).and_then(Self::use_spell).is_some();
        self.item_user = Some(uid);
        let mut fired = false;
        if !own && self.actor() == who {
            if let Some(f) = self.facing_entity() {
                let on = self.loaded.entities[f].uid;
                fired = self.fire(GameEvent::UseItem { item: item.to_string() }, super::Source::Entity(on));
            }
        }
        let actions = if fired { Vec::new() } else { self.collect(&GameEvent::UseItem { item: item.to_string() }, &super::Source::Item(item.to_string())) };
        self.item_user = None;
        if !own && !fired && actions.is_empty() {
            return Err("Nothing happens");
        }
        if consumable {
            self.bag_take(who, item, 1);
        }
        self.animate_on(&anim, super::animations::AnimTarget::Npc(uid));
        if own {
            self.use_magic_item_by(item, who, who);
        }
        for (a, _) in actions {
            let a = super::healing::redirect_heals(a);
            self.runner.push(&[a], &ActionCtx { owner: Some(uid), item: item.to_string(), subject: crate::events::runner::Subject::Member(uid) });
        }
        Ok(())
    }

    /// A healing item of party member `by`'s bag used on `target` (the hero or a member: the heal choice), as a potion
    /// given in a fight is: out of its bag, its own effect, its *on use* triggers on the target.
    pub(super) fn member_item_on(&mut self, item: &str, by: Who, target: Who) {
        if self.bag_count(by, item) == 0 {
            self.ui.toast(crate::lang::tr_ui("You don't have it").into_owned());
            return;
        }
        let anim = self.project.db.item(item).map(|d| d.use_anim.clone()).unwrap_or_default();
        let on = match target {
            Who::Player => super::animations::AnimTarget::Player,
            Who::Npc(uid) => super::animations::AnimTarget::Npc(uid),
        };
        self.animate_on(&anim, on);
        self.potion_on(item, by, target);
    }

    /// `memberbags=` for status: each party member's bag, slots used / its size, and the backpack it wears
    /// (`kit:3/30+small_backpack`; 0.44).
    pub(super) fn member_bags_status(&self) -> String {
        let v: Vec<String> = (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].active && self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()))
            .map(|i| {
                let who = Who::Npc(self.loaded.entities[i].uid);
                let pack = self.worn(who, EquipSlot::Back).map_or(String::new(), |id| format!("+{id}"));
                format!("{}:{}/{}{pack}", self.who_key(who), self.bag(who).len(), self.bag_size(who))
            })
            .collect();
        if v.is_empty() { "-".into() } else { v.join(",") }
    }
}
