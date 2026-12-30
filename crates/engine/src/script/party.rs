//! Script functions: the party: members, the leader, walking alone, formations, the dead, orders (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // (`join_party` / `leave_party` are `follow` / `stop_following` by the party's words: both stay.)
    let join = |c: &mut Ctx, t: &str| c.actions.push(Action::Companion { target: t.into(), join: true });
    let leave = |c: &mut Ctx, t: &str| c.actions.push(Action::Companion { target: t.into(), join: false });
    engine.register_fn("follow", with!(ctx, |c, t: &str| join(&mut c, t)));
    engine.register_fn("stop_following", with!(ctx, |c, t: &str| leave(&mut c, t)));
    engine.register_fn("join_party", with!(ctx, |c, t: &str| join(&mut c, t)));
    engine.register_fn("leave_party", with!(ctx, |c, t: &str| leave(&mut c, t)));
    // Waiting for the party (0.44): a character who isn't in it waits from now on at a map's spawn point (its *Left the
    // party* sends it to a tavern, `runtime/waiting.rs`); the game takes it once the script is done.
    fn wait_at(c: &mut Ctx, target: &str, map: &str, spawn: &str) {
        let owner = c.owner;
        c.world.asks.waits.push(crate::state::WaitAsk { target: target.into(), owner, map: map.into(), spawn: spawn.into() });
    }
    engine.register_fn("wait_at", with!(ctx, |c, t: &str, map: &str, spawn: &str| wait_at(&mut c, t, map, spawn)));
    engine.register_fn("wait_at", with!(ctx, |c, t: &str, map: &str| wait_at(&mut c, t, map, "")));
    engine.register_fn("is_own_member", with!(ctx, |c, name: &str| c.world.own_named(name).is_some()));
    engine.register_fn("waiting_members", with!(ctx, |c| {
        c.world
            .party.waiting
            .iter()
            .map(|w| {
                let mut m = Map::new();
                m.insert("name".into(), w.name.clone().into());
                m.insert("map".into(), w.at_map.clone().into());
                m.insert("at".into(), w.spawn.clone().into());
                m.insert("own".into(), (w.map == crate::state::OWN_MAP).into());
                Dynamic::from_map(m)
            })
            .collect::<Array>()
    }));
    // The party: the hero and the companions who joined (summoned creatures are no members).
    engine.register_fn("party_size", with!(ctx, |c| 1 + c.world.party.members.len() as i64));
    engine.register_fn("party_max", with!(ctx, |c| c.party_max as i64));
    engine.register_fn("party_full", with!(ctx, |c| 1 + c.world.party.members.len() as u32 >= c.party_max));
    // The leader (0.44): checks outside fights are its; at once, so a check right after is the new leader's.
    engine.register_fn("leader", with!(ctx, |c| c.world.leader_name()));
    fn set_leader(c: &mut Ctx, target: &str) {
        let t = target.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("player") || t.eq_ignore_ascii_case("hero") {
            c.world.hero_leads();
            return;
        }
        let name = match t {
            "self" => c.owner.and_then(|u| c.characters.iter().find(|s| s.0 == u).map(|s| s.1.clone())).unwrap_or_default(),
            n => n.to_string(),
        };
        let Some(m) = c.world.party.members.iter().find(|m| !name.is_empty() && m.name.eq_ignore_ascii_case(&name)) else {
            crate::say!(Script, "set_leader: '{target}' is no party member");
            return;
        };
        if m.down.is_some() {
            crate::say!(Script, "set_leader: '{target}' is down and can't lead");
            return;
        }
        let key = crate::state::WorldState::member_key(&m.map, m.uid);
        c.world.party.leading = c.leads.iter().find(|l| l.0 == key).map(|l| l.1.clone());
        c.world.party.leader = key;
    }
    engine.register_fn("set_leader", with!(ctx, |c, t: &str| set_leader(&mut c, t)));
    // Walking alone (0.44): one of the party walks by the keys and the clicks, the others wait (`runtime/walking.rs`); the
    // game takes it in its next frame, `walking()` says it at once.
    fn walk_alone(c: &mut Ctx, target: &str) {
        let t = target.trim();
        let name = match t {
            "self" => c.owner.and_then(|u| c.player.members.iter().find(|m| m.uid == u).map(|m| m.name.clone())).unwrap_or_default(),
            n => n.to_string(),
        };
        let walking = if name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("hero") {
            "player".to_string()
        } else if name.is_empty() || name.eq_ignore_ascii_case("party") {
            "party".to_string()
        } else if let Some(m) = c.player.members.iter().find(|m| m.name.eq_ignore_ascii_case(&name)) {
            m.name.clone()
        } else {
            crate::say!(Script, "walk_alone: '{target}' is no party member here");
            return;
        };
        c.world.asks.walk = Some(name);
        c.player.walking = walking;
    }
    engine.register_fn("walk_alone", with!(ctx, |c, t: &str| walk_alone(&mut c, t)));
    engine.register_fn("walk_together", with!(ctx, |c| walk_alone(&mut c, "party")));
    engine.register_fn("walking", with!(ctx, |c| c.player.walking.clone()));
    // Who set the running event off (0.44): a party member's name, "player" for the hero (and for nobody in particular).
    engine.register_fn("speaker", with!(ctx, |c| c.speaker.as_ref().map_or_else(|| "player".to_string(), |s| s.name.clone())));
    // The party's formation (0.44): the one it walks in outside fights, and the player's two own ones (`formation.rs`).
    engine.register_fn("set_formation", with!(ctx, |c, id: &str| {
        let id = id.trim().to_lowercase();
        if !crate::formation::IDS.contains(&id.as_str()) {
            crate::say!(Script, "set_formation: '{id}' is no formation ({})", crate::formation::IDS.join(", "));
            return false;
        }
        c.world.party.formation.chosen = id;
        true
    }));
    engine.register_fn("formation", with!(ctx, |c| c.world.party.formation.id().to_string()));
    engine.register_fn("set_own_formation", with!(ctx, |c, n: i64, slots: Array| {
        if n != 1 && n != 2 {
            crate::say!(Script, "set_own_formation: {n} is no own formation (1 or 2)");
            return false;
        }
        let mut list: Vec<crate::formation::Slot> = Vec::new();
        for s in &slots {
            let pair = s.clone().try_cast::<Array>().filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_int().ok()? as i32, a[1].as_int().ok()? as i32]));
            let Some(pair) = pair else {
                crate::say!(Script, "set_own_formation: each slot is a [column, row] pair of whole numbers");
                return false;
            };
            list.push(pair);
        }
        if let Err(e) = crate::formation::validate(&list, c.party_max as usize) {
            crate::say!(Script, "set_own_formation: {e}");
            return false;
        }
        c.world.party.formation.own[n as usize - 1] = list;
        true
    }));
    engine.register_fn("is_companion", with!(ctx, |c, name: &str| c.world.party.members.iter().any(|m| m.name == name)));
    engine.register_fn("companion_count", with!(ctx, |c| c.world.party.members.len() as i64));
    // Death in the party (0.44): the dead members by name, bringing one back without its body (a temple's service), and
    // whether its body is at hand (carried by the party, or lying on this map).
    engine.register_fn("is_dead", with!(ctx, |c, name: &str| c.world.dead_named(name).is_some()));
    engine.register_fn("dead_members", with!(ctx, |c| c.world.party.dead.iter().map(|d| Dynamic::from(d.member.name.clone())).collect::<Array>()));
    fn revive(c: &mut Ctx, name: &str, hp: i64) -> bool {
        if c.world.dead_named(name).is_none() {
            crate::say!(Script, "revive: '{name}' is no dead party member");
            return false;
        }
        c.world.asks.revivals.push((name.to_string(), hp.clamp(0, i32::MAX as i64) as i32));
        true
    }
    engine.register_fn("revive", with!(ctx, |c, name: &str| revive(&mut c, name, 1)));
    engine.register_fn("revive", with!(ctx, |c, name: &str, hp: i64| revive(&mut c, name, hp)));
    engine.register_fn("has_body", with!(ctx, |c, name: &str| {
        let Some(d) = c.world.dead_named(name) else { return false };
        let (key, id) = (d.key(), crate::state::body_item(&d.key()));
        let lying = c.world.maps.corpses.get(&c.world.place.map).is_some_and(|l| l.iter().any(|k| k.member == key));
        let members = c.world.party.members.iter().any(|m| m.sheet.inventory.count(&id) > 0);
        lying || c.world.hero.inventory.count(&id) > 0 || members
    }));
    engine.register_fn("keep_body", with!(ctx, |c, name: &str, days: Dynamic| {
        let days = super::num(&days) as f64;
        if days <= 0.0 {
            crate::say!(Script, "keep_body: a number of days above 0, please");
            return false;
        }
        let kept = c.world.keep_body(name, days);
        if !kept {
            crate::say!(Script, "keep_body: '{name}' is no dead party member");
        }
        kept
    }));
    // Orders: order("guard", "defend" | "attack" | "passive" | "stay" | "follow"), "all" = every companion.
    engine.register_fn("order", with!(ctx, |c, t: &str, o: &str| c.actions.push(Action::CompanionOrder { target: t.into(), order: o.into() })));
    engine.register_fn("order_of", with!(ctx, |c, name: &str| c.world.party.members.iter().find(|m| m.name == name).map_or(String::new(), |m| m.order.id().to_string())));
    engine.register_fn("open_companion", with!(ctx, |c, t: &str| c.actions.push(Action::OpenCompanion { target: t.into() })));
    engine.register_fn("is_staying", with!(ctx, |c, name: &str| c.world.party.members.iter().any(|m| m.name == name && m.post.is_some())));
}
