//! Script functions: what the hero and the party carry: items, money, food, magic items, equipment, merchants' stock, crafting (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // (Whoever set the event off: a party member's own bag, 0.44.)
    engine.register_fn("item_count", with!(ctx, |c, n: &str| match &c.speaker {
        Some(s) => s.count(n, &c.world) as i64,
        None => c.world.item_count(n) as i64,
    }));
    engine.register_fn("item_count", with!(ctx, |c, n: &str, t: &str| if t == "player" {
        c.world.item_count(n) as i64
    } else {
        c.member(t).map_or(-1, |m| m.items.iter().filter(|(id, _)| id == n).map(|(_, k)| *k as i64).sum())
    }));
    engine.register_fn("has_item", with!(ctx, |c, n: &str| match &c.speaker {
        Some(s) => s.count(n, &c.world) > 0,
        None => c.world.item_count(n) > 0,
    }));
    // Returns how many did not fit into the inventory (a party member who set the event off: its bag, the item given
    // by the game with the *Give item* queued here).
    engine.register_fn("give_item", with!(ctx, |c, n: &str, k: i64| {
        let c = &mut *c;
        let k = k.max(0) as u32;
        match &mut c.speaker {
            Some(s) if c.world.coin_worth(n).is_none() => {
                let lost = s.give(n, k, &mut c.world);
                if k > lost {
                    c.actions.push(Action::GiveItem { item: n.into(), count: k - lost });
                }
                lost as i64
            }
            _ => c.world.give_item(n, k) as i64,
        }
    }));
    engine.register_fn("take_item", with!(ctx, |c, n: &str, k: i64| {
        let c = &mut *c;
        let k = k.max(0) as u32;
        match &mut c.speaker {
            Some(s) if c.world.coin_worth(n).is_none() => {
                let taken = s.take(n, k, &mut c.world);
                if taken > 0 {
                    c.actions.push(Action::TakeItem { item: n.into(), count: taken });
                }
                taken as i64
            }
            _ => c.world.take_item(n, k) as i64,
        }
    }));
    // What the one who set the event off carries, worn first (a dead member's body is no item of theirs).
    engine.register_fn("carried_items", with!(ctx, |c| {
        let mut out: Vec<String> = Vec::new();
        if let Some(s) = c.sheet() {
            for item in s.equipment.stacks().map(|s| s.item.clone()).chain(s.inventory.item_ids()) {
                if crate::state::body_of(&item).is_none() && !out.contains(&item) {
                    out.push(item);
                }
            }
        }
        out.into_iter().map(Dynamic::from).collect::<Array>()
    }));
    engine.register_fn("item_title", with!(ctx, |c, item: &str| c.item_facts.get(item).map_or(String::new(), |f| crate::lang::tr(&f.0).to_string())));
    engine.register_fn("item_weight", with!(ctx, |c, item: &str| c.item_facts.get(item).map_or(0.0, |f| f.1 as f64)));
    // The party's stores: on no map, opened from anywhere, saved (`PartyState::stores`).
    engine.register_fn("open_store", with!(ctx, |c, name: &str, title: &str, slots: i64| {
        if name.trim().is_empty() {
            crate::say!(Script, "open_store: a store needs a name");
            return;
        }
        c.world.make_store(name, slots.clamp(1, crate::state::STORE_SLOTS as i64) as usize);
        let member = c.speaker.as_ref().and_then(|s| s.member);
        c.world.asks.store = Some(crate::state::StoreAsk { name: name.to_string(), title: title.to_string(), member });
    }));
    engine.register_fn("has_store", with!(ctx, |c, name: &str| c.world.party.stores.contains_key(name)));
    engine.register_fn("fetch_item", with!(ctx, |c, item: &str| {
        let place = c.world.item_lies(item);
        if place.is_empty() || crate::state::body_of(item).is_some() {
            return String::new();
        }
        // (Straight into a free slot, with its used charges.)
        if !c.sheet().is_some_and(|s| s.inventory.slots.iter().any(|s| s.is_none())) {
            return "full".to_string();
        }
        if let Some(stack) = c.world.fetch_item(item) {
            if let Some(s) = c.sheet_mut() {
                s.inventory.add_stack(stack);
            }
        }
        place.to_string()
    }));
    engine.register_fn("used_item", with!(ctx, |c| c.used_item.clone()));
    engine.register_fn("is_consumable", with!(ctx, |c, item: &str| c.consumables.contains(item)));
    // Magic items (immediate).
    engine.register_fn("attuned", with!(ctx, |c, item: &str| c.sheet().is_some_and(|s| s.attuned.iter().any(|a| a == item))));
    // (The rules of the window's: `Attuner::attune`; only the hour doesn't pass.)
    engine.register_fn("attune", with!(ctx, |c, item: &str| {
        let by = c.speaker.as_ref().map_or(&c.player.attuner, |s| &s.attuner).clone();
        let needs = c.attune_by.get(item).cloned();
        let ok = c.sheet_mut().is_some_and(|s| by.attune(s, item, needs.as_deref()).is_ok());
        // (A cursed item's curse falls on whoever attunes, named by the item: SRD 5.2.1 *Cursed Items*.)
        if ok && c.cursed_items.contains(item) {
            let target = c.subject();
            c.actions.push(Action::ApplyEffect { target, effect: crate::srd::ConditionSpec::boon(crate::srd::conditions::Buff::Curse { name: item.into(), does: Default::default() }, 0.0) });
        }
        ok
    }));
    engine.register_fn("end_attunement", with!(ctx, |c, item: &str| {
        let cursed = c.cursed_items.contains(item);
        let Some(s) = c.sheet_mut() else { return false };
        // (Not while a cursed item's curse binds them to it.)
        if cursed && crate::srd::conditions::buffs(&s.effects).any(|b| matches!(b, crate::srd::conditions::Buff::Curse { name, .. } if name == item)) {
            return false;
        }
        let before = s.attuned.len();
        s.attuned.retain(|a| a != item);
        s.attuned.len() < before
    }));
    engine.register_fn("item_charges", with!(ctx, |c, item: &str| {
        let max = c.item_charges.get(item).copied().unwrap_or(0);
        match c.sheet().and_then(|s| s.stack_of(item)) {
            Some(s) if max > 0 => max.saturating_sub(s.spent) as i64,
            _ => -1,
        }
    }));
    engine.register_fn("set_item_charges", with!(ctx, |c, item: &str, n: i64| {
        let max = c.item_charges.get(item).copied().unwrap_or(0);
        match c.sheet_mut().and_then(|s| s.stack_of_mut(item)) {
            Some(s) if max > 0 => {
                s.spent = max.saturating_sub((n.max(0) as u32).min(max));
                true
            }
            _ => false,
        }
    }));
    // Money in copper pieces (every coin item counts by its worth; change comes back).
    engine.register_fn("carried_weight", with!(ctx, |c| c.player.carried as f64));
    // What one of the party carries, by the hero ("player") or a member's name, the target last (-1: no such member).
    engine.register_fn("carried_weight", with!(ctx, |c, t: &str| if t == "player" { c.player.carried as f64 } else { c.member(t).map_or(-1.0, |m| m.carried as f64) }));
    engine.register_fn("carrying_capacity", with!(ctx, |c| c.player.capacity as f64));
    engine.register_fn("carrying_capacity", with!(ctx, |c, t: &str| if t == "player" { c.player.capacity as f64 } else { c.member(t).map_or(-1.0, |m| m.capacity as f64) }));
    engine.register_fn("money", with!(ctx, |c| c.world.money_cp() as i64));
    engine.register_fn("give_money", with!(ctx, |c, cp: i64| {
        c.world.give_cp(cp.max(0) as u32);
    }));
    engine.register_fn("take_money", with!(ctx, |c, cp: i64| c.world.pay_cp(cp.max(0) as u32)));
    engine.register_fn("eat", with!(ctx, |c, days: Dynamic| c.actions.push(Action::Nourish { food: num(&days).clamp(0.0, 100.0), water: 0.0 })));
    engine.register_fn("drink", with!(ctx, |c, days: Dynamic| c.actions.push(Action::Nourish { food: 0.0, water: num(&days).clamp(0.0, 100.0) })));
    engine.register_fn("format_money", |cp: i64| crate::srd::equipment::format_cp(cp.max(0) as u32, [&crate::lang::tr_ui("gp"), &crate::lang::tr_ui("sp"), &crate::lang::tr_ui("cp")]));
    // Merchants' stock (what villagers produce reaches their stall), and the day number for
    // "once a day" rules.
    engine.register_fn("add_stock", with!(ctx, |c, t: &str, item: &str, n: i64| c.actions.push(Action::ShopStock {
        target: t.into(),
        item: item.into(),
        op: crate::events::VarOp::Add,
        count: n.max(0) as u32,
        price: 0
    })));
    engine.register_fn("set_stock", with!(ctx, |c, t: &str, item: &str, n: i64| c.actions.push(Action::ShopStock {
        target: t.into(),
        item: item.into(),
        op: crate::events::VarOp::Set,
        count: n.max(0) as u32,
        price: 0
    })));
    engine.register_fn("stock_of", with!(ctx, |c, t: &str, item: &str| {
        let m = match t {
            "" | "self" => c.owner.and_then(|u| c.merchants.iter().find(|m| m.0 == u)),
            name => c.merchants.iter().find(|m| m.1 == name),
        };
        m.map_or(0, |m| m.2.iter().filter(|(i, _)| i == item).map(|(_, n)| *n as i64).sum())
    }));
    // Equipment and carried items of characters ("player", "self" or an entity name).
    engine.register_fn("equip", with!(ctx, |c, t: &str, item: &str| c.actions.push(Action::Equip { target: t.into(), item: item.into(), slot: None })));
    engine.register_fn("equip", with!(ctx, |c, t: &str, item: &str, slot: &str| match crate::defs::EquipSlot::parse(slot) {
        Some(slot) => c.actions.push(Action::Equip { target: t.into(), item: item.into(), slot: Some(slot) }),
        None => crate::say!(Script, "equip: unknown slot '{slot}' (weapon, offhand, clothing, head, body, ring, ring2…)"),
    }));
    engine.register_fn("unequip", with!(ctx, |c, t: &str, slot: &str| match crate::defs::EquipSlot::parse(slot) {
        Some(slot) => c.actions.push(Action::Unequip { target: t.into(), slot }),
        None => crate::say!(Script, "unequip: unknown slot '{slot}' (clothing, head, body, weapon, offhand)"),
    }));
    engine.register_fn("give_item_to", with!(ctx, |c, t: &str, item: &str, n: i64| c.actions.push(Action::GiveItemTo {
        target: t.into(),
        item: item.into(),
        count: n.max(0) as u32
    })));
    engine.register_fn("take_item_from", with!(ctx, |c, t: &str, item: &str, n: i64| c.actions.push(Action::TakeItemFrom {
        target: t.into(),
        item: item.into(),
        count: n.max(0) as u32
    })));
    engine.register_fn("can_craft", with!(ctx, |c, id: &str| c.recipes.iter().find(|r| r.id == id).is_some_and(|r| r.missing(&c.world, &c.tool_kinds).is_none())));
    engine.register_fn("open_crafting", with!(ctx, |c, station: &str| c.actions.push(Action::OpenCrafting { station: station.into(), title: String::new() })));
    engine.register_fn("open_crafting", with!(ctx, |c, station: &str, title: &str| c.actions.push(Action::OpenCrafting { station: station.into(), title: title.into() })));
    engine.register_fn("open_shop", with!(ctx, |c, t: &str| c.actions.push(Action::OpenShop { target: t.into() })));
}
