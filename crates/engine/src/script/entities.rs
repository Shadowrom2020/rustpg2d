//! Script functions: maps and what stands on them: props, characters, traps, chasms, corpses, enemy spawners (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    engine.register_fn("current_map", with!(ctx, |c| c.world.place.map.clone()));
    engine.register_fn("set_home", with!(ctx, |c, m: &str, on: bool| {
        if on {
            c.world.maps.homes.insert(m.to_string());
        } else {
            c.world.maps.homes.remove(m);
        }
    }));
    engine.register_fn("is_home", with!(ctx, |c, m: &str| c.world.maps.homes.contains(m)));
    engine.register_fn("knocked_out", with!(ctx, |c, name: &str| c.world.was_knocked_out(name)));
    engine.register_fn("rush_to", with!(ctx, |c, t: &str, to: &str| c.actions.push(Action::RushTo { target: t.into(), to: to.into() })));
    engine.register_fn("teleport", with!(ctx, |c, map: &str, spawn: &str| c.actions.push(Action::Teleport {
        map: map.into(),
        spawn: spawn.into()
    })));
    engine.register_fn("set_active", with!(ctx, |c, t: &str, a: bool| c.actions.push(Action::SetActive {
        target: t.into(),
        active: a
    })));
    engine.register_fn("fall", with!(ctx, |c, feet: i64| c.actions.push(Action::Fall { feet: feet.clamp(0, 10_000) as u32 })));
    // Chasms (0.43): who lies at the bottom of one, where they are, climbing out.
    engine.register_fn("in_chasm", with!(ctx, |c, t: &str| match t {
        "player" => c.world.place.in_chasm.is_some(),
        "" | "self" => c.owner.is_some_and(|u| c.chasm_bottom.iter().any(|n| n.0 == u)),
        name => c.chasm_bottom.iter().any(|n| n.1 == name),
    }));
    engine.register_fn("in_chasm", with!(ctx, |c, uid: i64| c.chasm_bottom.iter().any(|n| n.0 as i64 == uid)));
    engine.register_fn("is_chasm", with!(ctx, |c, x: Dynamic, y: Dynamic| {
        let t = (num(&x).floor() as i32, num(&y).floor() as i32);
        c.chasm_tiles.contains_key(&t) && !c.bridged.contains(&t)
    }));
    engine.register_fn("climb_out", with!(ctx, |c, t: &str| c.actions.push(Action::ClimbOut { target: t.into() })));
    // Characters' HP: "player", "self", a name, or an entity uid (SELF); -1 = no such character.
    engine.register_fn("hp_of", with!(ctx, |c, t: &str| match t {
        "player" => c.world.hero.hp.unwrap_or(0) as i64,
        "" | "self" => c.owner.and_then(|u| c.characters.iter().find(|ch| ch.0 == u)).map_or(-1, |ch| ch.2 as i64),
        name => c.characters.iter().find(|ch| ch.1 == name).map_or(-1, |ch| ch.2 as i64),
    }));
    engine.register_fn("hp_of", with!(ctx, |c, uid: i64| c.characters.iter().find(|ch| ch.0 as i64 == uid).map_or(-1, |ch| ch.2 as i64)));
    // Bestiary: how many characters of a definition the player has defeated.
    engine.register_fn("defeated_count", with!(ctx, |c, id: &str| c.world.defeated(id) as i64));
    // Corpses on the current map (`runtime/corpses.rs`): their uids, oldest first, and how many items one still holds.
    engine.register_fn("corpses", with!(ctx, |c| c.world.maps.corpses.get(&c.world.place.map).map_or(Array::new(), |v| v.iter().map(|k| Dynamic::from(k.uid as i64)).collect())));
    engine.register_fn("loot_left", with!(ctx, |c, uid: i64| u32::try_from(uid).ok().and_then(|u| c.world.corpse_items(&c.world.place.map, u)).map_or(-1, |n| n as i64)));
    engine.register_fn("patrol", with!(ctx, |c, t: &str| c.actions.push(Action::Patrol { target: t.into(), active: true, points: Vec::new() })));
    engine.register_fn("patrol", with!(ctx, |c, t: &str, pts: Array| {
        // [[x, y], [x, y], ...] in tile coordinates.
        let points = pts
            .into_iter()
            .filter_map(|p| {
                let a = p.try_cast::<Array>()?;
                Some((a.first()?.as_int().ok()? as i32, a.get(1)?.as_int().ok()? as i32))
            })
            .collect();
        c.actions.push(Action::Patrol { target: t.into(), active: true, points })
    }));
    engine.register_fn("stop_patrol", with!(ctx, |c, t: &str| c.actions.push(Action::Patrol { target: t.into(), active: false, points: Vec::new() })));
    engine.register_fn("turn_hostile", with!(ctx, |c, target: &str| c.actions.push(Action::TurnHostile { target: target.into(), hostile: true })));
    // (Healed and calm unless the options say no; until the `hour` they name (`until` is a word of Rhai itself), else for good.)
    fn send_home(c: &mut Ctx, target: &str, map: &str, spot: &str, o: &rhai::Map) {
        let yes = |k: &str| o.get(k).and_then(|v| v.as_bool().ok()).unwrap_or(true);
        c.actions.push(Action::SendHome { target: target.into(), map: map.into(), spot: spot.into(), until: o.get("hour").map(num), heal: yes("heal"), calm: yes("calm") });
    }
    engine.register_fn("send_home", with!(ctx, |c, t: &str, map: &str, spot: &str| send_home(&mut c, t, map, spot, &rhai::Map::new())));
    engine.register_fn("send_home", with!(ctx, |c, t: &str, map: &str, spot: &str, o: rhai::Map| send_home(&mut c, t, map, spot, &o)));
    engine.register_fn("calm_down", with!(ctx, |c, target: &str| c.actions.push(Action::TurnHostile { target: target.into(), hostile: false })));
    engine.register_fn("pick_pocket", with!(ctx, |c, target: &str| c.actions.push(Action::PickPocket { target: target.into() })));
    engine.register_fn("lockpick", with!(ctx, |c, difficulty: i64, var: &str| c.actions.push(Action::Lockpick { difficulty: difficulty.max(0) as u32, var: var.into() })));
    engine.register_fn("follow_schedule", with!(ctx, |c, t: &str| c.actions.push(Action::Schedule { target: t.into(), active: true })));
    engine.register_fn("stop_schedule", with!(ctx, |c, t: &str| c.actions.push(Action::Schedule { target: t.into(), active: false })));
    // Enemy spawners of a map ("" = the current one), all or one zone by name.
    engine.register_fn("disable_spawners", with!(ctx, |c, map: &str| c.actions.push(Action::SetSpawners { map: map.into(), zone: String::new(), active: false })));
    engine.register_fn("disable_spawners", with!(ctx, |c, map: &str, zone: &str| c.actions.push(Action::SetSpawners { map: map.into(), zone: zone.into(), active: false })));
    engine.register_fn("enable_spawners", with!(ctx, |c, map: &str| c.actions.push(Action::SetSpawners { map: map.into(), zone: String::new(), active: true })));
    engine.register_fn("defeat_enemies", with!(ctx, |c| c.actions.push(Action::DefeatEnemies)));
    engine.register_fn("enable_spawners", with!(ctx, |c, map: &str, zone: &str| c.actions.push(Action::SetSpawners { map: map.into(), zone: zone.into(), active: true })));
    engine.register_fn("set_state", with!(ctx, |c, t: &str, s: &str| c.actions.push(Action::SetState { target: t.into(), state: s.into() })));
    engine.register_fn("move_by", with!(ctx, |c, t: &str, dx: i64, dy: i64| c.actions.push(Action::Move {
        target: t.into(),
        dx: dx as i32,
        dy: dy as i32
    })));
    engine.register_fn("face", with!(ctx, |c, t: &str, dir: &str| {
        let facing = match dir {
            "up" => Facing::Up,
            "left" => Facing::Left,
            "right" => Facing::Right,
            _ => Facing::Down,
        };
        c.actions.push(Action::Face { target: t.into(), facing })
    }));
    // A character ("player" works too): companions, friendly characters, enemies (negative hurts).
    engine.register_fn("heal_character", with!(ctx, |c, t: &str, n: i64| c.actions.push(Action::HealCharacter { target: t.into(), amount: n as i32 })));
    engine.register_fn("set_locked", with!(ctx, |c, t: &str, locked: bool| c.actions.push(Action::SetLocked {
        target: t.into(),
        locked
    })));
    // Whether a prop is locked: "self", a name or an entity uid (SELF); false without a lock.
    engine.register_fn("is_locked", with!(ctx, |c, t: &str| {
        let owner = c.owner;
        c.locks.iter().any(|l| l.2 && if t.is_empty() || t == "self" { Some(l.0) == owner } else { l.1 == t })
    }));
    engine.register_fn("is_locked", with!(ctx, |c, uid: i64| c.locks.iter().any(|l| l.2 && l.0 as i64 == uid)));
    // Objects: a prop's hit points (-1 without object statistics), damage to one (queued).
    engine.register_fn("prop_hp", with!(ctx, |c, t: &str| {
        let owner = c.owner;
        c.objects.iter().find(|o| if t.is_empty() || t == "self" { Some(o.0) == owner } else { o.1 == t }).map_or(-1, |o| o.2 as i64)
    }));
    engine.register_fn("trap_state", with!(ctx, |c, t: &str| c.traps.iter().find(|x| x.0 == t).map_or(String::new(), |x| x.1.clone())));
    engine.register_fn("disarm_trap", with!(ctx, |c, t: &str| c.actions.push(Action::DisarmTrap { target: t.into() })));
    engine.register_fn("damage_prop", with!(ctx, |c, t: &str, amount: i64| c.actions.push(Action::DamageProp { target: t.into(), amount: amount as i32, damage_type: None })));
    engine.register_fn("damage_prop", with!(ctx, |c, t: &str, amount: i64, kind: &str| c.actions.push(Action::DamageProp { target: t.into(), amount: amount as i32, damage_type: crate::srd::DamageType::parse(kind) })));
}
