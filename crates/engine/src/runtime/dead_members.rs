//! Death in the party (0.44): a party member dies by the rules (three failed death saves, massive damage, a deadly
//! fall, Power Word Kill). It is no member any more (the party's size, the experience, the lead), but its record stays
//! in `WorldState.party.dead`. Where it died its body lies as a corpse (`corpses.rs`) holding its bag and gear and the body
//! itself, an item the game makes (`state::body_item`, "the body of NAME", weighing what the character weighs and
//! what it still holds): taken out of the corpse's loot window it is carried like any item (it counts in the carrier's
//! load, goes from member to member, is never sold), and dropped from a bag it lies there again as the body, on any
//! map, with what it held. A body that lies decays as any corpse (its time runs only while it lies; leaving the map),
//! its things then lie on the ground; the member stays dead.
//!
//! The magic that brings back the dead (`SpellPart::Revive`) acts on a body: the one at the square it is cast at, or
//! outside fights the nearest within reach, else one the caster carries; a spell that works without the body (True
//! Resurrection) offers the dead to choose from. A limit of a minute or less (Revivify) counts a minute of play
//! (`WorldState.clock.play_clock`). A member brought back joins again if the party has room (else it stays or heads home as
//! a member who is dismissed), with its level, experience and choices, its things as they are: what the body held is
//! its own again, what was taken stays with whoever has it. Scripts: `is_dead`, `dead_members`, `revive`, `has_body`,
//! `keep_body` (Gentle Repose: the days a body keeps count for no limit, and it doesn't decay meanwhile, `WorldState::keep_body`).

use gfx::prelude::*;

use super::who::Who;
use super::{Game, Mover};
use crate::defs::{EquipSlot, ItemDef};
use crate::inventory::ItemStack;
use crate::lang::tr_ui;
use crate::path::TilePos;
use crate::state::{body_item, body_of, Corpse, DeadMember, Equipment, NpcItems, WorldState};

/// The variable the choice of whom to bring back answers into.
const REVIVE_ANSWER: &str = "_revive_answer";

/// What of `worn` is still among `held` (what a corpse or a carried body wears of what it still holds).
fn worn_still(worn: &Equipment, held: &[ItemStack]) -> Equipment {
    let mut out = worn.clone();
    for s in EquipSlot::ALL {
        if out.item(s).is_some_and(|item| !held.iter().any(|h| h.item == item)) {
            *out.slot_mut(s) = None;
        }
    }
    out
}

impl Game {
    /// What the body of a character weighs in pounds: its definition's own weight, else by its size (`size`: its stat
    /// block's, Medium without one).
    fn body_weight(&self, def: &str, size: Option<crate::srd::Size>) -> f32 {
        let d = self.project.db.character(def);
        match d.map(|d| d.weight).filter(|w| *w > 0.0) {
            Some(w) => w,
            None => size.or_else(|| d.and_then(|d| d.stats.as_ref()).map(|b| b.size)).unwrap_or_default().body_weight(),
        }
    }

    /// A dead member's name as players read it.
    pub(super) fn dead_name(&self, d: &DeadMember) -> String {
        if !d.shown.is_empty() {
            d.shown.clone()
        } else if d.member.name.is_empty() {
            self.project.db.character(&d.def).map_or_else(|| d.def.clone(), |c| crate::lang::tr(&c.name))
        } else {
            d.member.name.clone()
        }
    }

    /// The items the dead members' bodies are, one each (in no project's definitions; after the dead list or what a
    /// carried body holds changed, and after loading): "NAME's body" (the name players read), with the engine's own icon, one to a slot, worth nothing, weighing the
    /// body and what it still holds.
    pub(super) fn sync_body_defs(&mut self) {
        self.project.db.items.retain(|d| body_of(&d.id).is_none());
        let made: Vec<ItemDef> = self
            .world
            .party.dead
            .iter()
            .map(|d| ItemDef { name: tr_ui("{}'s body").replacen("{}", &self.dead_name(d), 1), icon: crate::icons::BODY_ICON.into(), weight: d.weight, max_stack: 1, ..ItemDef::fresh(&body_item(&d.key())) })
            .collect();
        self.project.db.items.extend(made);
        self.project.db.reindex();
        // (What a carried body holds weighs with it: a body inside another counts as it weighs itself.)
        let extra: Vec<(String, f32)> = self.world.party.dead.iter().map(|d| (body_item(&d.key()), d.things.iter().map(|s| self.project.db.item(&s.item).map_or(0.0, |x| x.weight * s.count as f32)).sum())).collect();
        for (id, w) in extra {
            if let Some(def) = self.project.db.items.iter_mut().find(|x| x.id == id) {
                def.weight += w;
            }
        }
    }

    /// Party member `i` dies: no member any more, its record into the dead list. `body`: where it died its body lies as a
    /// corpse holding its bag, its gear and the body (without corpses in the project the body is gone at once and its
    /// things lie on the ground); false (a deadly fall): body and things are lost with it.
    pub(super) fn member_dies(&mut self, i: usize, body: bool) {
        if self.spared(i) {
            return;
        }
        let uid = self.loaded.entities[i].uid;
        // (In its Wild Shape: itself again, to lie as itself.)
        if self.member_shape(Who::of(uid)).is_some() {
            self.revert_member(uid);
        }
        let size = self.who_block(Who::of(uid)).map(|b| b.size);
        let name = self.display_name(i);
        let Some(link) = self.loaded.entities[i].companion.take() else { return };
        let Some(k) = self.world.party.members.iter().position(|c| c.map == link.map && c.uid == link.uid) else { return };
        let mut member = self.world.party.members.remove(k);
        let key = WorldState::member_key(&link.map, link.uid);
        if self.world.party.leader == key {
            self.world.hero_leads();
        }
        if let Some((source, _)) = member.sheet.concentration.take() {
            self.end_spell_of(&source);
        }
        (member.sheet.hp, member.down, member.post, member.wake_at, member.sheet.shape, member.sheet.inspiration_armed) = (None, None, None, None, None, false);
        // (Death ends its conditions, its temporary hit points and its weapon's poison.)
        (member.sheet.effects, member.sheet.coating, member.sheet.temp_hp) = (Vec::new(), None, 0);
        let (now, map) = (self.world.total_hours(), self.loaded.map.name.clone());
        let e = &mut self.loaded.entities[i];
        // (Its things are the body's now.)
        let things = NpcItems::unpacked(&mut member.sheet);
        let (pos, facing, def, look, fall) = (e.body.pos, e.body.facing, e.def.clone(), e.person.appearance.clone(), e.lying.fall.take());
        (e.own_hp, e.active, e.body.moving) = (0, false, false);
        e.follow = Default::default();
        e.fighter.weapon = None;
        let weight = self.body_weight(&def, size);
        let mut dead = DeadMember { member, def: def.clone(), shown: name.clone(), at: now, play_at: self.world.clock.play_clock, weight, ..Default::default() };
        dead.rt = Some((map.clone(), uid));
        let shown = dead.member.name.clone();
        self.world.party.dead.push(dead);
        self.sync_body_defs();
        let NpcItems { equipment: worn, inventory: carried } = things;
        let mut stacks: Vec<ItemStack> = worn.stacks().cloned().collect();
        stacks.extend(carried);
        if body && self.project.config.corpse_minutes > 0 && !map.is_empty() {
            stacks.push(ItemStack::new(&body_item(&key), 1));
            let c = Corpse { uid: self.world.next_corpse_uid(&map), of: link.uid, def, name: shown, x: pos.x, y: pos.y, facing, at: now, worn, member: key };
            self.put_corpse(c, &stacks, Some(look), fall);
        } else if body && !map.is_empty() {
            let u = self.u();
            for (k, s) in stacks.into_iter().enumerate() {
                self.place_pile(s, pos + super::corpses::loot_spot(k) * u, Some(now));
            }
        }
        self.ui.toast(tr_ui("{} is dead. Only magic that brings back the dead can help now.").replacen("{}", &name, 1));
    }

    /// The corpses of member corpse `c`'s body whose body was taken (from its loot window, a script): the corpse goes,
    /// and what it still held goes with the body, to lie with it again when it is laid down. Every frame.
    pub(super) fn bodies_taken(&mut self) {
        let map = self.loaded.map.name.clone();
        let taken: Vec<u32> = self
            .world
            .maps.corpses
            .get(&map)
            .into_iter()
            .flatten()
            .filter(|c| !c.member.is_empty() && self.world.maps.containers.get(&map).and_then(|m| m.get(&c.uid)).is_none_or(|inv| inv.count(&body_item(&c.member)) == 0))
            .map(|c| c.uid)
            .collect();
        for uid in taken {
            let Some((c, held)) = self.world.remove_corpse(&map, uid) else { continue };
            if self.inv.looting_uid() == Some(uid) {
                self.inv.close();
            }
            self.loaded.entities.retain(|e| !(e.uid == uid && e.lying.corpse.is_some()));
            let now = self.world.total_hours();
            if let Some(d) = self.world.party.dead.iter_mut().find(|d| d.key() == c.member) {
                d.lain = (now - c.at + d.keeps_for(now)).max(0.0);
                d.worn = worn_still(&c.worn, &held);
                d.things = held;
            }
            self.sync_body_defs();
        }
    }

    /// A carried body laid down at `pos` on this map (dropped from a bag): it lies there again as the body, holding what
    /// it held when it was taken; its time runs on from where it stopped. Its corpse's uid (None: no such dead member,
    /// or between maps).
    pub(super) fn lay_body(&mut self, key: &str, pos: Vec2) -> Option<u32> {
        let map = self.loaded.map.name.clone();
        if map.is_empty() {
            return None;
        }
        let (now, facing) = (self.world.total_hours(), self.player().facing);
        let uid = self.world.next_corpse_uid(&map);
        let d = self.world.party.dead.iter_mut().find(|d| d.key() == key)?;
        let mut stacks = std::mem::take(&mut d.things);
        let worn = std::mem::take(&mut d.worn);
        stacks.push(ItemStack::new(&body_item(key), 1));
        let c = Corpse { uid, of: d.member.uid, def: d.def.clone(), name: d.member.name.clone(), x: pos.x, y: pos.y, facing, at: now - d.lain + d.keeps_for(now), worn, member: key.to_string() };
        self.put_corpse(c, &stacks, None, None);
        self.sync_body_defs();
        Some(uid)
    }

    /// Takes dead member `d`'s body away wherever it is (it is brought back): a corpse on any map (what it held), or
    /// the body item from a bag, a member's, a container, a store of the party's (what the body holds). What the body held, which of it it
    /// wore, and where it lay (its map and feet).
    fn take_body(&mut self, d: &mut DeadMember) -> (Vec<ItemStack>, Equipment, Option<(String, Vec2)>) {
        let (key, id) = (d.key(), body_item(&d.key()));
        let lying = self.world.maps.corpses.iter().find_map(|(m, l)| l.iter().find(|c| c.member == key).map(|c| (m.clone(), c.uid)));
        if let Some((map, uid)) = lying {
            let Some((c, mut held)) = self.world.remove_corpse(&map, uid) else { return Default::default() };
            if map == self.loaded.map.name {
                if self.inv.looting_uid() == Some(uid) {
                    self.inv.close();
                }
                self.loaded.entities.retain(|e| !(e.uid == uid && e.lying.corpse.is_some()));
            }
            held.retain(|s| s.item != id);
            let worn = worn_still(&c.worn, &held);
            return (held, worn, Some((map, vec2(c.x, c.y))));
        }
        // Carried: the hero's bag, a member's, someone else's here (saved with it), anyone's saved items, a container.
        let mut found = self.world.hero.inventory.remove(&id, 1) > 0;
        if !found {
            found = self.world.party.members.iter_mut().any(|c| c.sheet.inventory.remove(&id, 1) > 0);
        }
        if !found {
            if let Some(uid) = self.loaded.entities.iter().find(|e| e.person.things.inventory.iter().any(|s| s.item == id)).map(|e| e.uid) {
                found = self.bag_remove(Who::of(uid), &id, 1) > 0;
            }
        }
        if !found {
            for list in self.world.maps.npc_items.values_mut().flat_map(|m| m.values_mut()) {
                if list.inventory.iter().any(|s| s.item == id) {
                    list.inventory.retain(|s| s.item != id);
                    found = true;
                    break;
                }
            }
        }
        if !found {
            for inv in self.world.maps.containers.values_mut().flat_map(|m| m.values_mut()).chain(self.world.party.stores.values_mut()) {
                if inv.remove(&id, 1) > 0 {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return Default::default();
        }
        (std::mem::take(&mut d.things), std::mem::take(&mut d.worn), None)
    }

    /// Brings dead member `key` back with `hp` hit points (0 = all): where its body lay on this map, else beside `near`.
    /// It joins the party again if there is room (in a fight it fell in, back in the order), else it stays or heads home
    /// as a dismissed member does. False: no such dead member.
    pub(super) fn raise_member(&mut self, key: &str, hp: i32, near: Vec2) -> bool {
        let Some(k) = self.world.party.dead.iter().position(|d| d.key() == key) else { return false };
        let mut d = self.world.party.dead.remove(k);
        let (mut things, worn, lay) = self.take_body(&mut d);
        // Its things are its own again: what it wore and still has on again, the rest in its bag.
        let mut equipment = Equipment::default();
        for s in EquipSlot::ALL {
            let Some(w) = worn.get(s) else { continue };
            if let Some(h) = things.iter_mut().find(|h| h.item == w.item && h.count >= w.count) {
                h.count -= w.count;
                *equipment.slot_mut(s) = Some(w.clone());
            }
        }
        things.retain(|h| h.count > 0);
        let mut member = d.member.clone();
        (member.sheet.equipment, member.sheet.inventory) = NpcItems { equipment, inventory: things }.packed(&self.project);
        let gear = member.sheet.equipment.clone();
        member.sheet.hp = None;
        let (map, placed) = (member.map.clone(), member.uid);
        // (With the number it had.)
        self.world.party.members.push(member);
        let runtime_uid = self.world.party.members.last().map_or(0, super::companions::member_uid);
        self.sync_body_defs();
        let Some(inst) = self.placed_instance(&map, placed) else {
            crate::say!(Game, "{key} is no longer placed: back in the party, it shows on the next map");
            return true;
        };
        let pos = match lay {
            Some((m, p)) if m == self.loaded.map.name => p,
            _ => near,
        };
        let mut rt = self.build_placed(&map, &inst);
        // (The entity it was where it died, when that is this map, wherever its body went since: its runtime uid, so a fight it fell in has
        // it back, and no second figure of that uid stands there and takes what is meant for it.)
        let old = d.rt.as_ref().filter(|(m, _)| *m == self.loaded.map.name).and_then(|(_, u)| self.loaded.entities.iter().position(|e| e.uid == *u && !e.active && e.companion.is_none()));
        super::companions::make_companion(&mut rt, &map, inst.triggers.clone(), runtime_uid);
        self.dress_member(&mut rt, &gear);
        if let Some(c) = self.world.party.members.last() {
            super::companions::less_lost(&mut rt, &c.sheet);
        }
        let uid = rt.uid;
        let body = rt.body.clone();
        rt.body.pos = self.free_spot(&body, pos, Mover::itself(Who::of(uid)));
        rt.home = rt.body.pos;
        let i = match old {
            Some(j) => {
                self.loaded.entities[j] = rt;
                j
            }
            None => {
                self.loaded.entities.push(rt);
                self.loaded.entities.len() - 1
            }
        };
        self.refresh_member(uid);
        let max = self.loaded.entities[i].max_hp.max(1);
        self.set_hp_at(i, if hp <= 0 { max } else { hp.min(max) });
        self.occupy(i);
        // (In a fight it is back in the order.)
        if let Some(f) = self.fight.as_mut().and_then(|c| c.order.iter_mut().find(|f| f.who == Who::of(uid))) {
            f.out = false;
            f.down = false;
            f.saves = Default::default();
        }
        let name = self.display_name(i);
        let line = format!("{name} {}", tr_ui("is back among the living"));
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
        if self.party_count() > self.party_max() {
            self.dismiss(i, false);
        }
        true
    }

    /// Whether dead member `d` died within a revival spell's limit of `hours`: one of a minute or less (Revivify's) counts
    /// a minute of play (`WorldState.clock.play_clock`), a longer one game hours; the time its body keeps (`keep_body`) counts for neither.
    fn within_limit(&self, d: &DeadMember, hours: f32) -> bool {
        let minutes = hours as f64 * 60.0;
        if minutes <= 1.05 {
            // (While its body keeps the minute stands still.)
            let dead = if d.keeps_for(self.world.total_hours()) > 0.0 { d.kept_play } else { self.world.clock.play_clock - d.play_at };
            dead <= minutes.min(1.0) * 60.0
        } else {
            self.world.total_hours() - d.at <= hours as f64
        }
    }

    /// A revival spell of `caster` (`SpellPart::Revive`), at `point` in a fight (the square it was cast at; None outside
    /// fights: the caster's reach): a dead member's body there, a member only down there, a body the caster carries, or
    /// (`without_body`) one of the dead chosen. Back with 1 hit point or all (`full`).
    pub(super) fn revive_spell(&mut self, caster: Who, within: f32, full: bool, without_body: bool, point: Option<TilePos>) {
        let ts = self.ts();
        let at = self.who_pos(caster);
        // (A thing on the aimed square or next to it; outside fights within 2.5 tiles of the caster.)
        let near = |g: &Game, p: Vec2| -> Option<f32> {
            match point {
                Some(t) => {
                    let q = g.tile_of(p);
                    let d = (q.0 - t.0).abs().max((q.1 - t.1).abs());
                    (d <= 1).then_some(d as f32)
                }
                None => Some(p.distance(at)).filter(|d| *d <= 2.5 * ts),
            }
        };
        let hp = if full { 0 } else { 1 };
        let map = self.loaded.map.name.clone();
        let lying = self.world.maps.corpses.get(&map).into_iter().flatten().filter(|c| !c.member.is_empty()).filter_map(|c| near(self, vec2(c.x, c.y)).map(|d| (c.member.clone(), d))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let down = self.loaded.entities.iter().enumerate().filter(|(_, e)| e.active && super::companions::down_in(&self.world, e)).filter_map(|(i, e)| near(self, e.body.pos).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let carried = || -> Option<String> {
            self.bag(caster).into_iter().find_map(|s| body_of(&s.item).map(str::to_string))
        };
        let say = |g: &mut Game, line: String| if g.fight.is_some() { g.fight_log(line) } else { g.ui.toast(line) };
        let body = if down.is_some() && lying.is_none() { None } else { lying.or_else(carried) };
        if let Some(key) = body {
            let Some(d) = self.world.party.dead.iter().find(|d| d.key() == key) else { return };
            if !self.within_limit(d, within) {
                let line = format!("{}: {}", self.dead_name(d), tr_ui("dead too long for this spell"));
                say(self, line);
                return;
            }
            self.raise_member(&key, hp, at);
            return;
        }
        if let Some(i) = down {
            // Only down: up again with 1 hit point or all.
            let uid = self.loaded.entities[i].uid;
            let max = self.loaded.entities[i].max_hp;
            self.set_hp_at(i, if full { max } else { 1 });
            if let Some(f) = self.fight.as_mut().and_then(|c| c.order.iter_mut().find(|f| f.who == Who::of(uid))) {
                (f.out, f.down, f.saves) = (false, false, Default::default());
            }
            if let Some(l) = self.who_conditions_mut(Who::of(uid)) {
                crate::srd::conditions::remove(l, crate::srd::Condition::Unconscious);
            }
            self.companion_healed(i);
            let line = format!("{} {}", self.display_name(i), tr_ui("is back among the living"));
            say(self, line);
            return;
        }
        if without_body {
            let keys: Vec<String> = self.world.party.dead.iter().filter(|d| self.within_limit(d, within)).map(DeadMember::key).collect();
            match keys.len() {
                0 => {}
                1 => {
                    self.raise_member(&keys[0], hp, at);
                    return;
                }
                _ => {
                    self.ask_whom_to_revive(keys, hp);
                    return;
                }
            }
        }
        say(self, tr_ui("No one fallen within reach").into_owned());
    }

    /// A spell that works without the body and several dead: the player chooses whom it brings back.
    fn ask_whom_to_revive(&mut self, keys: Vec<String>, hp: i32) {
        let names: Vec<String> = keys.iter().filter_map(|k| self.world.party.dead.iter().find(|d| d.key() == *k)).map(|d| self.dead_name(d)).collect();
        self.world.story.vars.remove(REVIVE_ANSWER);
        let ask = crate::events::Action::Choice { speaker: String::new(), text: tr_ui("Whom shall the spell bring back?").into_owned(), options: names, var: REVIVE_ANSWER.into(), shown_if: Vec::new() };
        self.events.runner.push(&[ask], &crate::events::runner::ActionCtx::default());
        self.party.reviving = Some((keys, hp));
    }

    /// Every frame: the dead `revive(name)` asked for come back (beside the hero, or where the body lies here); the one
    /// chosen for a spell without the body, once the choice is answered.
    pub(super) fn update_reviving(&mut self) {
        for (name, hp) in std::mem::take(&mut self.world.asks.revivals) {
            match self.world.dead_named(&name).map(DeadMember::key) {
                Some(key) => {
                    self.raise_member(&key, hp, self.player().pos);
                }
                None => crate::say!(Script, "revive: '{name}' is no dead party member"),
            }
        }
        if self.party.reviving.is_none() || self.events.runner.busy() || self.ui.dialog_open() {
            return;
        }
        let Some((keys, hp)) = self.party.reviving.take() else { return };
        let chosen = self.world.story.vars.remove(REVIVE_ANSWER).and_then(|k| keys.get(k.max(0) as usize).cloned());
        if let Some(key) = chosen {
            self.raise_member(&key, hp, self.player().pos);
        }
    }

    /// `dead=`: the dead party members and where their bodies are, `NAME:lying@X,Y` (on this map, its tile),
    /// `NAME:lying>MAP` (on another), `NAME:carried>WHO` (in the hero's bag, `player`, or a member's, by the name scripts
    /// use), `NAME:kept` (in a
    /// container or a store), `NAME:gone` (decayed, or lost); `-` for none. A space in a name as `_`.
    pub(super) fn dead_status(&self) -> String {
        let ts = self.ts();
        let list: Vec<String> = self
            .world
            .party.dead
            .iter()
            .map(|d| {
                let (key, id) = (d.key(), body_item(&d.key()));
                // (The name scripts use, as `companions=` says it.)
                let name = if d.member.name.is_empty() { self.dead_name(d) } else { d.member.name.clone() }.replace(' ', "_");
                let lying = self.world.maps.corpses.iter().find_map(|(m, l)| l.iter().find(|c| c.member == key).map(|c| (m, c)));
                let at = if let Some((m, c)) = lying {
                    if *m == self.loaded.map.name {
                        format!("lying@{},{}", (c.x / ts).floor(), ((c.y - 1.0) / ts).floor())
                    } else {
                        format!("lying>{m}")
                    }
                } else if self.world.hero.inventory.count(&id) > 0 {
                    "carried>player".into()
                } else if let Some(j) = self.loaded.entities.iter().position(|e| e.companion.is_some() && self.bag_of(e).iter().any(|s| s.item == id)) {
                    let e = &self.loaded.entities[j];
                    format!("carried>{}", if e.name.is_empty() { self.display_name(j) } else { e.name.clone() }.replace(' ', "_"))
                } else if self.world.maps.containers.values().flat_map(|m| m.values()).chain(self.world.party.stores.values()).any(|inv| inv.count(&id) > 0) || self.world.maps.npc_items.values().flat_map(|m| m.values()).any(|n| n.inventory.iter().any(|s| s.item == id)) {
                    "kept".into()
                } else {
                    "gone".into()
                };
                format!("{name}:{at}")
            })
            .collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(",")
        }
    }
}
