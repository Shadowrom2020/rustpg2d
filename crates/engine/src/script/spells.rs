//! Script functions: spells and what they show: slots, casting, targeting, flying sprites, areas, lights (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Magic.
    engine.register_fn("knows_spell", with!(ctx, |c, id: &str| match &c.speaker {
        Some(s) => s.knows(id, &c.world),
        None => c.world.hero.spells.contains(id) || c.player.prepared.iter().any(|s| s == id),
    }));
    engine.register_fn("spell_slots", with!(ctx, |c, l: Dynamic| c.player.slots.get((num(&l) as usize).wrapping_sub(1)).map_or(0, |s| s.0 as i64)));
    engine.register_fn("slots_left", with!(ctx, |c, l: Dynamic| c.player.slots.get((num(&l) as usize).wrapping_sub(1)).map_or(0, |s| s.1 as i64)));
    // (Whoever set the event off, the caster in a spell's script; a DC of 8 for someone who casts nothing is what the rules make of it.)
    engine.register_fn("spell_dc", with!(ctx, |c| match &c.speaker {
        Some(s) => c.player.members.iter().find(|m| m.name == s.name).map_or(8, |m| m.spell_dc as i64),
        None => c.player.spell_dc as i64,
    }));
    engine.register_fn("restore_slots", with!(ctx, |c| {
        c.world.hero.slots_spent = [0; 9];
        for s in &mut c.player.slots {
            s.1 = s.0;
        }
    }));
    engine.register_fn("is_prepared", with!(ctx, |c, id: &str| c.player.prepared.iter().any(|s| s == id)));
    engine.register_fn("prepare_spell", with!(ctx, |c, id: &str| {
        if c.player.prepared.iter().any(|s| s == id) {
            return true;
        }
        if !c.player.preparable.iter().any(|s| s == id) || c.player.prepared.len() >= c.player.prepare_max {
            return false;
        }
        c.player.prepared.push(id.to_string());
        c.world.hero.prepared = c.player.prepared.clone();
        true
    }));
    engine.register_fn("concentrating", with!(ctx, |c| c.sheet().and_then(|s| s.concentration.as_ref()).map_or(String::new(), |x| x.0.split('@').next().unwrap_or("").to_string())));
    // (On the caster itself: whoever set the event off, else the hero.)
    engine.register_fn("cast_spell", with!(ctx, |c, id: &str| c.actions.push(Action::CastSpell { spell: id.into(), target: String::new(), free: false })));
    engine.register_fn("cast_spell", with!(ctx, |c, id: &str, t: &str, free: bool| c.actions.push(Action::CastSpell { spell: id.into(), target: t.into(), free })));
    // Characters' spells (companions cast Heal and Bolt from their mana).
    engine.register_fn("teach_spell", with!(ctx, |c, t: &str, spell: &str| c.actions.push(Action::TeachSpell { target: t.into(), spell: spell.into() })));
    engine.register_fn("npc_knows_spell", with!(ctx, |c, t: &str, spell: &str| {
        let who = match t {
            "" | "self" => c.owner.and_then(|u| c.casters.iter().find(|m| m.0 == u)),
            name => c.casters.iter().find(|m| m.1 == name),
        };
        who.is_some_and(|m| m.2.iter().any(|s| s == spell))
    }));
    engine.register_fn("learn_spell", with!(ctx, |c, id: &str| c.actions.push(Action::LearnSpell { spell: id.into() })));
    // (Numbers may be integers or floats in any mix.)
    engine.register_fn("damage_around", with!(ctx, |c, d: Dynamic, r: Dynamic| c.actions.push(Action::DamageAround { damage: num(&d).round() as i32, radius: num(&r), damage_type: None })));
    engine.register_fn("damage_around", with!(ctx, |c, d: Dynamic, r: Dynamic, t: &str| c.actions.push(Action::DamageAround { damage: num(&d).round() as i32, radius: num(&r), damage_type: damage_type(t) })));
    engine.register_fn("player_light", with!(ctx, |c, r: Dynamic, s: Dynamic| c.actions.push(player_light(&r, &s, &Map::new()))));
    engine.register_fn("player_light", with!(ctx, |c, r: Dynamic, s: Dynamic, o: Map| c.actions.push(player_light(&r, &s, &o))));
    engine.register_fn("light_at", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic, s: Dynamic| c.actions.push(light_at(&x, &y, &r, &s, &Map::new()))));
    engine.register_fn("light_at", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic, s: Dynamic, o: Map| c.actions.push(light_at(&x, &y, &r, &s, &o))));
    engine.register_fn("heal_area", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic, n: Dynamic| c.actions.push(Action::HealArea {
        x: num(&x),
        y: num(&y),
        radius: num(&r),
        amount: num(&n).round() as i32
    })));
    // Spell effects: targeting, flying sprites, one-shot animations, area damage. Positions are
    // tile coordinates (numbers, fractions allowed: 10.5 = middle of tile 10).
    engine.register_fn("aim", with!(ctx, |c, f: &str| c.actions.push(Action::Aim { function: f.into() })));
    engine.register_fn("fly", with!(ctx, |c, sheet: &str, x: Dynamic, y: Dynamic, f: &str| c.actions.push(fly(sheet, &x, &y, f, &Map::new()))));
    engine.register_fn("fly", with!(ctx, |c, sheet: &str, x: Dynamic, y: Dynamic, f: &str, o: Map| c.actions.push(fly(sheet, &x, &y, f, &o))));
    engine.register_fn("effect", with!(ctx, |c, sheet: &str, x: Dynamic, y: Dynamic| c.actions.push(Action::Effect {
        sprite: fx_sprite(sheet, &Map::new()),
        x: num(&x),
        y: num(&y)
    })));
    engine.register_fn("effect", with!(ctx, |c, sheet: &str, x: Dynamic, y: Dynamic, o: Map| c.actions.push(Action::Effect {
        sprite: fx_sprite(sheet, &o),
        x: num(&x),
        y: num(&y)
    })));
    engine.register_fn("damage_area", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic, d: Dynamic| c.actions.push(Action::DamageArea {
        x: num(&x),
        y: num(&y),
        radius: num(&r),
        damage: num(&d).round() as i32,
        damage_type: None
    })));
    engine.register_fn("damage_area", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic, d: Dynamic, t: &str| c.actions.push(Action::DamageArea {
        x: num(&x),
        y: num(&y),
        radius: num(&r),
        damage: num(&d).round() as i32,
        damage_type: damage_type(t)
    })));
    engine.register_fn("douse", with!(ctx, |c, x: Dynamic, y: Dynamic, r: Dynamic| c.actions.push(Action::Douse { x: num(&x), y: num(&y), radius: num(&r) })));
}
