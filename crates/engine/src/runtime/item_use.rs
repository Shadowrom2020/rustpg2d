//! What somebody of the party gets and uses, asked by [`Who`]: the hero and a member use what is in their own bag the same
//! way (0.45; from the window, the action bar's Use list for the one who acts, [`Game::actor`], or on their turn in a
//! fight): [`Game::use_item`]. What an item's *on use* triggers give or take (a pack unpacked: *Give item*) goes into and
//! out of the user's bag (`ActionCtx::subject`). (What they carry: `things.rs`.)

use super::healing::HealSource;
use super::who::Who;
use super::Game;
use crate::defs::EquipSlot;
use crate::events::runner::ActionCtx;
use crate::events::GameEvent;

/// An item being used, and what the items used this frame gave.
#[derive(Default)]
pub(super) struct ItemUse {
    /// The party member using an item of its own bag while its *Use item* triggers are collected (0.44,
    /// `item_use.rs`): they get it as `ActionCtx::subject`.
    pub(super) user: Option<super::who::Who>,
    /// What items used gave this frame (used item, the member it went to or None for the hero, item, count): said in
    /// one toast at the frame's end (`item_use.rs`, `say_unpacked`).
    pub(super) unpacked: Vec<(String, Option<u32>, String, u32)>,
}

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
        (Some(i), self.bag_add(Who::of(uid), crate::inventory::ItemStack::new(item, count)))
    }

    /// "Inventory full: Rope x2 lost", in the player's language.
    pub(super) fn say_lost(&mut self, item: &str, lost: u32) {
        let name = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name).to_string());
        self.ui.toast(crate::lang::tr_ui(&format!("Inventory full: {name} x{lost} lost")).into_owned());
    }

    /// *Give item* of an item used (its *on use* event, `ActionCtx::item`): given without a line each, said at the
    /// frame's end in one ([`Game::say_unpacked`]: a pack's seven things make one toast, not seven).
    pub(super) fn give_unpacked(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        let (who, lost) = match ctx.member() {
            Some(uid) => (Some(uid), self.give_member_quiet(uid, item, count).1),
            None => (None, self.world.give_item(item, count)),
        };
        if lost > 0 {
            self.say_lost(item, lost);
        }
        if count > lost {
            self.item_use.unpacked.push((ctx.item.clone(), who, item.to_string(), count - lost));
        }
    }

    /// Says what items used gave this frame: one thing as before ("Got Rope", "Fenwick takes Rope."), several in one
    /// line ("You unpack the Scholar's Pack: 7 items.", "Fenwick unpacks the Scholar's Pack: 7 items.").
    pub(super) fn say_unpacked(&mut self) {
        if self.item_use.unpacked.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.item_use.unpacked);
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

    /// `who` uses `item`, which it carries: a wand's or staff's spells (in a fight the Cast window with them), gear put on, a
    /// scroll or spell book read, a weapon coated; what is in front of the one who acts: a lock its key is for, a plot for
    /// seeds; furniture placed; a healing item on whom the player picks; else on itself ([`Game::use_item_on`]). In a fight
    /// on its own turn alone: the Utilize action, a potion (or antitoxin) as a Bonus Action (SRD 5.2.1, *Using a Potion*).
    /// Why not, when it can't.
    pub(super) fn use_item(&mut self, who: Who, item: &str) -> Result<(), &'static str> {
        // (Someone away, or a summoned creature, uses nothing.)
        if self.sheet(who).is_none() || !self.loaded.entities.who(who).is_some_and(|e| e.active) {
            return Err("Nothing happens");
        }
        if self.carried_count(who, item) == 0 {
            return Err("You don't have it");
        }
        if self.fight.as_ref().is_some_and(|c| c.current().who != who || c.current().ai) {
            return Err("Not your turn");
        }
        if self.lies_dying(who) {
            return Err("can't act");
        }
        // Script hook: a use can be stopped.
        if self.hooked("item_use") {
            let m = self.hook("item_use", crate::hooks::map([("item", item.into()), ("cancel", false.into()), ("user", self.who_key(who).into())]));
            if crate::hooks::flag(&m, "cancel") {
                return Ok(());
            }
        }
        let d = self.project.db.item(item).cloned().ok_or("No such item")?;
        // An item that casts spells (a wand, a staff): its spell, with charges.
        if d.magic.as_ref().is_some_and(|m| !m.spells.is_empty()) {
            if self.fight.is_some() {
                self.open_item_casts(item);
                return Ok(());
            }
            return self.cast_from_item_by(who, item);
        }
        // (A ring or a cloak worn already whose magic is used while it is.)
        if self.worn_uses(who).iter().any(|u| u.0 == item) {
            return self.use_worn(who, item);
        }
        // (What stops gear from being put on, it says itself.)
        if self.project.db.slot_of(item).is_some() {
            self.equip_item(who, item);
            return Ok(());
        }
        // Scrolls and spell books: a wizard copies the spell, another caster whose list has it casts it once (in a fight it
        // is aimed like Cast, and used up when it is cast), anyone else can't.
        if !d.teaches.is_empty() {
            if self.read_scroll(who, &d.teaches, d.consumable)? && d.consumable {
                self.bag_take(who, item, 1);
            }
            return Ok(());
        }
        // An injury or contact poison coats the weapon in hand (its Bonus Action, `coat_with`).
        if self.coat_with(who, item) {
            return Ok(());
        }
        let bonus = super::drunk_as_bonus(&d);
        self.fight_use_free(who, bonus)?;
        // What stands in front of the one who acts (nobody else reaches it).
        if self.actor() == who {
            if let Some(f) = self.facing_entity() {
                // The right key on a lock opens it, on an opened one it locks it again (containers too).
                if self.active_lock(f).is_some_and(|l| l.key == item) {
                    if self.try_unlock(f, Some(item)) && self.loaded.entities[f].active {
                        self.try_open_container(f);
                    }
                    return self.fight_use(who, bonus);
                }
                if self.relockable(f).is_some_and(|l| l.key == item) && self.try_relock(f, Some(item)) {
                    return self.fight_use(who, bonus);
                }
            }
            // Seeds are planted on the farm plot.
            if self.plant_on_facing(item, who) {
                return self.fight_use(who, bonus);
            }
        }
        // Furniture is placed in front of whoever carries it (in a home of the player's).
        if let Some(placed) = self.place_furniture(who, item) {
            return if placed { self.fight_use(who, bonus) } else { Ok(()) };
        }
        // A healing item asks whom to heal while there is somebody else to heal.
        if self.start_heal_pick(who, HealSource::Item(item.to_string())) {
            return Ok(());
        }
        self.use_item_on(item, who, who)
    }

    /// [`Game::use_item`], a refusal said in a toast (and returned).
    pub(super) fn use_item_said(&mut self, who: Who, item: &str) -> Result<(), &'static str> {
        let r = self.use_item(who, item);
        if let Err(why) = r {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
        r
    }

    /// `item` of `by`'s bag used on `target` (`by` itself; the hero or a member chosen in the heal choice): its magic's own
    /// effect and its *on use* triggers; on itself by the one who acts, an item without an effect of its own first sets off
    /// what the thing in front does with it. Used up when consumable; in a fight it takes the turn's action (a potion the
    /// Bonus Action). Why not, when it can't.
    pub(super) fn use_item_on(&mut self, item: &str, by: Who, target: Who) -> Result<(), &'static str> {
        if self.carried_count(by, item) == 0 {
            return Err("You don't have it");
        }
        let d = self.project.db.item(item).cloned().ok_or("No such item")?;
        let bonus = super::drunk_as_bonus(&d);
        self.fight_use_free(by, bonus)?;
        let own = Self::use_spell(&d).is_some();
        let ev = GameEvent::UseItem { item: item.to_string() };
        self.item_use.user = Some(by);
        let front = (!own && by == target && self.actor() == by).then(|| self.facing_entity()).flatten().map(|f| self.loaded.entities[f].uid);
        let fired = front.is_some_and(|on| self.fire(ev.clone(), super::Source::Entity(on)));
        let actions = if fired { Vec::new() } else { self.collect(&ev, &super::Source::Item(item.to_string())) };
        self.item_use.user = None;
        if !own && !fired && actions.is_empty() {
            return Err("Nothing happens");
        }
        self.fight_use(by, bonus)?;
        if self.fight.is_some() {
            let what = crate::lang::tr(&d.name);
            let line = match (by == target, bonus) {
                (true, true) => "{} drinks {}.",
                (true, false) => "{} uses {}.",
                (false, _) => "{} gives {} to {}.",
            };
            let line = crate::lang::tr_ui(line).replacen("{}", &self.who_name(by), 1).replacen("{}", &what, 1).replacen("{}", &self.who_name(target), 1);
            self.fight_log(line);
        }
        self.item_acts(&d, by, target, actions.into_iter().map(|a| a.0).collect());
        Ok(())
    }

    /// `by`'s item `d` acts on `target`: one is used up (when consumable; first, so that a pack's things go into the slot it
    /// leaves), its animation, its magic's own effect, then `actions`, its *on use* triggers', with a target who isn't the
    /// hero as "self" (*Heal player* heals that one) and what they give or take in `by`'s bag.
    fn item_acts(&mut self, d: &crate::defs::ItemDef, by: Who, target: Who, actions: Vec<crate::events::Action>) {
        if d.consumable {
            self.bag_take(by, &d.id, 1);
        }
        self.animate_on(&d.use_anim, target);
        self.use_magic(d, by, target);
        let owner = target.npc();
        for a in actions {
            // (Actions say "player" for the hero, "self" for anyone else.)
            let a = if owner.is_some() { super::healing::redirect_heals(a) } else { a };
            self.events.runner.push(&[a], &ActionCtx { owner, item: d.id.clone(), subject: Some(by) });
        }
    }

    /// A healing potion of `giver`'s acts on `target` (its cost and its line in the log are the caller's: a fighter played
    /// by the AI drinks, an ally at 0 hit points is given one).
    pub(in crate::runtime) fn potion_on(&mut self, item: &str, giver: Who, target: Who) {
        let Some(d) = self.project.db.item(item).cloned() else { return };
        self.item_use.user = Some(giver);
        let actions = self.collect(&GameEvent::UseItem { item: item.to_string() }, &super::Source::Item(item.to_string()));
        self.item_use.user = None;
        self.item_acts(&d, giver, target, actions.into_iter().map(|a| a.0).collect());
    }

    /// In a fight: whether `who` can use an item now, on its own turn with its Bonus Action (`bonus`: a potion, a poison
    /// applied) or its action free (Fast Hands: either); outside one always.
    fn fight_use_free(&self, who: Who, bonus: bool) -> Result<(), &'static str> {
        let Some(c) = &self.fight else { return Ok(()) };
        if c.current().who != who || c.current().ai {
            return Err("Not your turn");
        }
        match bonus {
            true if c.turn.bonus => Err("Bonus action used"),
            false if c.turn.action && !self.utilizes_with_bonus(who) => Err("Action used"),
            _ => Ok(()),
        }
    }

    /// [`Game::fight_use_free`], and takes it.
    pub(super) fn fight_use(&mut self, who: Who, bonus: bool) -> Result<(), &'static str> {
        self.fight_use_free(who, bonus)?;
        // (Fast Hands: the bonus action does for the Utilize action, SRD 5.2.1.)
        let bonus = bonus || self.utilizes_with_bonus(who);
        if let Some(c) = &mut self.fight {
            *(if bonus { &mut c.turn.bonus } else { &mut c.turn.action }) = true;
        }
        Ok(())
    }

    /// `memberbags=` for status: each party member's bag, slots used / its size, and the backpack it wears
    /// (`kit:3/30+small_backpack`; 0.44).
    pub(super) fn member_bags_status(&self) -> String {
        let v: Vec<String> = (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].active && self.loaded.entities[i].companion.as_ref().is_some_and(|l| !l.map.is_empty()))
            .map(|i| {
                let who = self.loaded.entities[i].who();
                let pack = self.worn(who, EquipSlot::Back).map_or(String::new(), |id| format!("+{id}"));
                format!("{}:{}/{}{pack}", self.who_key(who), self.bag(who).len(), self.bag_size(who))
            })
            .collect();
        if v.is_empty() { "-".into() } else { v.join(",") }
    }
}
