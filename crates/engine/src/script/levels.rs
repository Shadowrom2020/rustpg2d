//! Script functions: experience, levels, classes and feats (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Experience and levels.
    engine.register_fn("xp", with!(ctx, |c| c.world.hero.xp.min(i64::MAX as u64) as i64));
    engine.register_fn("level", with!(ctx, |c| c.speaker.as_ref().map_or(c.world.player_level(), |s| s.level) as i64));
    engine.register_fn("give_xp", with!(ctx, |c, n: i64| c.actions.push(Action::GiveXp { amount: n, target: String::new() })));
    // A party member's experience: give_xp(50, "dagny") (the target last), xp("dagny") (-1 = no member).
    engine.register_fn("give_xp", with!(ctx, |c, n: i64, t: &str| {
        let member = matches!(t, "" | "self" | "player") || c.world.party.members.iter().any(|m| m.name.eq_ignore_ascii_case(t));
        if member {
            c.actions.push(Action::GiveXp { amount: n, target: if t == "player" { String::new() } else { t.into() } });
        } else {
            crate::say!(Script, "give_xp: '{t}' is no party member; nothing happens");
        }
    }));
    engine.register_fn("xp", with!(ctx, |c, t: &str| match t {
        "" | "player" => c.world.hero.xp.min(i64::MAX as u64) as i64,
        name => c.world.party.members.iter().find(|m| m.name.eq_ignore_ascii_case(name)).map_or(-1, |m| m.sheet.xp.min(i64::MAX as u64) as i64),
    }));
    engine.register_fn("xp_for_level", |n: i64| crate::progression::Progression::default().xp_for_level(n.clamp(1, 20) as u32) as i64);
    engine.register_fn("class", with!(ctx, |c| match &c.speaker {
        Some(s) => s.classes.first().map_or(String::new(), |h| h.0.class.clone()),
        None => c.world.hero.class.as_ref().map_or(String::new(), |h| h.class.clone()),
    }));
    engine.register_fn("subclass", with!(ctx, |c| match &c.speaker {
        Some(s) => s.classes.first().map_or(String::new(), |h| h.0.subclass.clone()),
        None => c.world.hero.class.as_ref().map_or(String::new(), |h| h.subclass.clone()),
    }));
    engine.register_fn("resource", with!(ctx, |c, id: &str| c.player.resources.iter().find(|r| r.0 == id).map_or(0, |r| r.1)));
    engine.register_fn("class_level", with!(ctx, |c| match &c.speaker {
        Some(s) => s.classes.first().map_or(0, |x| x.1 as i64),
        None => c.world.class_levels().first().map_or(0, |x| x.1 as i64),
    }));
    // (Multiclassing: every class with its own level.)
    engine.register_fn("class_level", with!(ctx, |c, class: &str| c.speaker.as_ref().map_or_else(|| c.world.class_level(class), |s| s.class_level(class)) as i64));
    engine.register_fn("classes", with!(ctx, |c| match &c.speaker {
        Some(s) => s.classes.iter().map(|(h, _)| Dynamic::from(h.class.clone())).collect::<Array>(),
        None => c.world.class_levels().into_iter().map(|(h, _)| Dynamic::from(h.class.clone())).collect::<Array>(),
    }));
    engine.register_fn("has_feature", with!(ctx, |c, id: &str| c.speaker.as_ref().map_or(&c.player.features, |s| &s.features).iter().any(|f| f == id)));
    // (One of the party by name: the hero ("player") or a member, the target last.)
    engine.register_fn("has_feature", with!(ctx, |c, id: &str, t: &str| if t == "player" { Some(&c.player.features) } else { c.member(t).map(|m| &m.features) }.is_some_and(|fs| fs.iter().any(|f| f == id))));
    // Feats (`feats.rs`): taken at level-ups, in the creator, or given.
    engine.register_fn("give_feat", with!(ctx, |c, id: &str| c.actions.push(Action::GiveFeat { feat: id.into() })));
    engine.register_fn("has_feat", with!(ctx, |c, id: &str| c.speaker.as_ref().map_or_else(|| c.world.has_feat(id), |s| s.feats.iter().any(|f| f == id))));
    engine.register_fn("feats", with!(ctx, |c| match &c.speaker {
        Some(s) => s.feats.iter().map(|f| Dynamic::from(f.clone())).collect::<Array>(),
        None => c.world.taken_feats().into_iter().map(|f| Dynamic::from(f.id)).collect::<Array>(),
    }));
    engine.register_fn("level_up_pending", with!(ctx, |c| !c.world.party.levelups.is_empty()));
    engine.register_fn("set_class", with!(ctx, |c, t: &str, class: &str| c.actions.push(Action::SetClass { target: t.into(), class: class.into(), level: 0 })));
    engine.register_fn("set_class", with!(ctx, |c, t: &str, class: &str, l: Dynamic| c.actions.push(Action::SetClass { target: t.into(), class: class.into(), level: num(&l).clamp(0.0, 20.0) as u32 })));
}
