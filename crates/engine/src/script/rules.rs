//! Script functions: the SRD's rules: dice, checks, abilities, conditions, contagions, curses, rests, fights (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // The SRD rules: dice, abilities, checks (they roll at once, into the roll log).
    engine.register_fn("roll", with!(ctx, |c, dice: &str| c.world.roll_dice(dice).map_or(0, |r| r.total)));
    // Checks outside fights: passive values, group checks, contests.
    engine.register_fn("search_roll", with!(ctx, |c| c.world.person.last_search.unwrap_or(-1)));
    engine.register_fn("passive", with!(ctx, |c, what: &str| match &c.speaker {
        Some(s) => c.world.passive_as(&s.lead(&c.world), what),
        None => c.world.lead_passive(what),
    }
    .unwrap_or(-1)));
    engine.register_fn("group_check", with!(ctx, |c, what: &str, dc: i64| {
        let party = c.player.party.clone();
        c.world.group_check(what, dc as i32, &party)
    }));
    fn contest_with(c: &mut Ctx, what: &str, name: &str, against: &str) -> bool {
        let who = match name {
            "" | "self" => c.owner.and_then(|u| c.stat_blocks.iter().find(|s| s.0 == u)),
            n => c.stat_blocks.iter().find(|s| s.1 == n),
        };
        let Some((_, n, block)) = who.cloned() else {
            crate::say!(Script, "contest: no character '{name}' with a stat block on this map");
            return false;
        };
        c.world.contest(what, &n, &block, against)
    }
    engine.register_fn("contest", with!(ctx, |c, what: &str, name: &str| contest_with(&mut c, what, name, "")));
    engine.register_fn("contest", with!(ctx, |c, what: &str, name: &str, against: &str| contest_with(&mut c, what, name, against)));
    // (By the party member who set the event off, else by the leader.)
    fn check_by(c: &mut Ctx, what: &str, dc: i64, mode: crate::srd::Mode, save: bool) -> bool {
        let lead = c.speaker.as_ref().map(|s| s.lead(&c.world));
        match lead {
            Some(l) => c.world.check_as(&l, what, dc as i32, mode, save),
            // (A saving throw outside an event of a member's is the hero's own.)
            None if save => c.world.check(what, dc as i32, mode, true),
            None => c.world.lead_check(what, dc as i32, mode),
        }
        .is_some_and(|r| r.success == Some(true))
    }
    engine.register_fn("check", with!(ctx, |c, what: &str, dc: i64| check_by(&mut c, what, dc, crate::srd::Mode::Normal, false)));
    engine.register_fn("check", with!(ctx, |c, what: &str, dc: i64, mode: &str| check_by(&mut c, what, dc, crate::srd::Mode::parse(mode), false)));
    engine.register_fn("save", with!(ctx, |c, ability: &str, dc: i64| check_by(&mut c, ability, dc, crate::srd::Mode::Normal, true)));
    engine.register_fn("save", with!(ctx, |c, ability: &str, dc: i64, mode: &str| check_by(&mut c, ability, dc, crate::srd::Mode::parse(mode), true)));
    engine.register_fn("modifier", with!(ctx, |c, what: &str| {
        let w = what.trim();
        match (w.strip_prefix("save:"), &c.speaker) {
            (Some(a), Some(s)) => crate::state::WorldState::bonus_as(&s.lead(&c.world), a, true),
            (Some(a), None) => c.world.check_bonus(a, true),
            (None, Some(s)) => crate::state::WorldState::bonus_as(&s.lead(&c.world), w, false),
            (None, None) => c.world.lead_bonus(w, false),
        }
        .unwrap_or_else(|| {
            crate::say!(Script, "modifier: '{what}' is no ability, skill or tool");
            0
        })
    }));
    engine.register_fn("ability", with!(ctx, |c, name: &str| crate::srd::Ability::parse(name).map_or(0, |a| c.speaker.as_ref().map_or(&c.world.person.abilities, |s| &s.block.abilities).score(a) as i64)));
    engine.register_fn("set_ability", with!(ctx, |c, name: &str, score: i64| match crate::srd::Ability::parse(name) {
        Some(a) => c.world.base_abilities_mut().set(a, score.clamp(1, 30) as i32),
        None => crate::say!(Script, "set_ability: '{name}' is no ability (str, dex, con, int, wis, cha)"),
    }));
    engine.register_fn("proficiency", with!(ctx, |c| crate::srd::abilities::proficiency_bonus(c.world.player_level()) as i64));
    engine.register_fn("is_proficient", with!(ctx, |c, what: &str| match &c.speaker {
        Some(s) => crate::state::WorldState::proficient_as(&s.lead(&c.world), what),
        None => c.world.lead_proficient(what),
    }));
    engine.register_fn("set_proficient", with!(ctx, |c, what: &str, on: bool| c.world.set_proficient(what, on)));
    // Conditions (SRD); the status effect functions of 0.27 map onto them.
    engine.register_fn("apply_condition", with!(ctx, |c, t: &str, cond: &str, secs: Dynamic| {
        if let Some(k) = condition(cond) {
            c.actions.push(Action::ApplyEffect { target: t.into(), effect: crate::srd::ConditionSpec::new(k, num(&secs)) });
        }
    }));
    engine.register_fn("apply_condition", with!(ctx, |c, t: &str, cond: &str, secs: Dynamic, o: Map| {
        let k = if cond.trim().is_empty() { Some(crate::srd::Condition::Any) } else { condition(cond) };
        if let Some(k) = k {
            c.actions.push(Action::ApplyEffect { target: t.into(), effect: condition_spec(k, num(&secs), &o) });
        }
    }));
    engine.register_fn("remove_condition", with!(ctx, |c, t: &str, cond: &str| {
        let k = if cond.trim().is_empty() { Some(crate::srd::Condition::Any) } else { condition(cond) };
        if let Some(k) = k {
            c.actions.push(Action::CureEffect { target: t.into(), kind: Some(k) });
        }
    }));
    engine.register_fn("has_condition", with!(ctx, |c, cond: &str| condition(cond).is_some_and(|k| c.sheet().is_some_and(|s| crate::srd::conditions::has(&s.effects, k)))));
    engine.register_fn("has_condition", with!(ctx, |c, t: &str, cond: &str| {
        let Some(k) = condition(cond) else { return false };
        match t {
            "player" => crate::srd::conditions::has(&c.world.hero.effects, k),
            "" | "self" => c.owner.and_then(|u| c.npc_conditions.iter().find(|n| n.0 == u)).is_some_and(|n| crate::srd::conditions::has(&n.2, k)),
            name => c.npc_conditions.iter().find(|n| n.1 == name).is_some_and(|n| crate::srd::conditions::has(&n.2, k)),
        }
    }));
    engine.register_fn("has_condition", with!(ctx, |c, uid: i64, cond: &str| {
        let Some(k) = condition(cond) else { return false };
        c.npc_conditions.iter().find(|n| n.0 as i64 == uid).is_some_and(|n| crate::srd::conditions::has(&n.2, k))
    }));
    engine.register_fn("srd_attribution", with!(ctx, |c| c.srd_attribution.clone()));
    engine.register_fn("exhaustion", with!(ctx, |c| c.sheet().map_or(0, |s| crate::srd::conditions::exhaustion(&s.effects)) as i64));
    engine.register_fn("set_exhaustion", with!(ctx, |c, n: i64| if let Some(s) = c.sheet_mut() {
        crate::srd::conditions::set_exhaustion(&mut s.effects, n.clamp(0, 6) as u8);
    }));
    engine.register_fn("give_heroic_inspiration", with!(ctx, |c| {
        let given = c.sheet_mut().is_some_and(|s| !std::mem::replace(&mut s.inspiration, true));
        if given {
            let who = c.subject();
            c.world.asks.inspiration_given.push(who);
        }
        given
    }));
    engine.register_fn("has_heroic_inspiration", with!(ctx, |c| c.sheet().is_some_and(|s| s.inspiration)));
    engine.register_fn("take_heroic_inspiration", with!(ctx, |c| c.sheet_mut().is_some_and(|s| std::mem::take(&mut s.inspiration))));
    engine.register_fn("short_rest", with!(ctx, |c| c.actions.push(Action::ShortRest)));
    engine.register_fn("hours_until_long_rest", with!(ctx, |c| c.world.hours_until_long_rest()));
    engine.register_fn("start_combat", with!(ctx, |c| c.actions.push(Action::StartCombat)));
    engine.register_fn("in_combat", with!(ctx, |c| c.player.combat_round > 0));
    engine.register_fn("combat_round", with!(ctx, |c| c.player.combat_round as i64));
    engine.register_fn("long_rest", with!(ctx, |c| c.actions.push(Action::LongRest { hours: 8.0 })));
    engine.register_fn("long_rest", with!(ctx, |c, h: Dynamic| c.actions.push(Action::LongRest { hours: num(&h).max(0.0) })));
    // SRD: the hero's armor class and hit dice, a character's stat block (-1 without one).
    engine.register_fn("armor_class", with!(ctx, |c| c.player.armor_class as i64));
    engine.register_fn("hit_dice", with!(ctx, |c| c.speaker.as_ref().map_or(c.player.hit_dice, |s| s.hit_dice) as i64));
    engine.register_fn("npc_stat", with!(ctx, |c, t: &str, field: &str| {
        let who = match t {
            "" | "self" => c.owner.and_then(|u| c.stat_blocks.iter().find(|s| s.0 == u)),
            name => c.stat_blocks.iter().find(|s| s.1 == name),
        };
        who.and_then(|s| s.2.field(field)).unwrap_or(-1)
    }));
    engine.register_fn("npc_stat", with!(ctx, |c, uid: i64, field: &str| c.stat_blocks.iter().find(|s| s.0 as i64 == uid).and_then(|s| s.2.field(field)).unwrap_or(-1)));
    engine.register_fn("poison", with!(ctx, |c, t: &str, item: &str| c.actions.push(Action::Poison { target: t.into(), item: item.into() })));
    engine.register_fn("change_shape", with!(ctx, |c, who: &str, form: &str| c.actions.push(Action::ChangeShape { who: who.into(), form: form.into(), keep_hp: true })));
    engine.register_fn("change_shape", with!(ctx, |c, who: &str, form: &str, keep_hp: bool| c.actions.push(Action::ChangeShape { who: who.into(), form: form.into(), keep_hp })));
    engine.register_fn("own_shape", with!(ctx, |c, who: &str| c.actions.push(Action::ChangeShape { who: who.into(), form: String::new(), keep_hp: true })));
    engine.register_fn("infect", with!(ctx, |c, d: &str| c.actions.push(Action::ExposeDisease { disease: d.into(), save: true })));
    engine.register_fn("cure_disease", with!(ctx, |c, d: &str| c.actions.push(Action::CureDisease { disease: d.into() })));
    engine.register_fn("has_disease", with!(ctx, |c, d: &str| c.sheet().is_some_and(|s| s.diseases.iter().any(|x| d.is_empty() || x.id == d))));
    engine.register_fn("curse", with!(ctx, |c, t: &str, name: &str| c.actions.push(Action::ApplyEffect { target: t.into(), effect: crate::srd::ConditionSpec::boon(crate::srd::conditions::Buff::Curse { name: name.into(), does: Default::default() }, 0.0) })));
    engine.register_fn("curse", with!(ctx, |c, t: &str, name: &str, secs: Dynamic| c.actions.push(Action::ApplyEffect { target: t.into(), effect: crate::srd::ConditionSpec::boon(crate::srd::conditions::Buff::Curse { name: name.into(), does: Default::default() }, num(&secs).max(0.0)) })));
    engine.register_fn("remove_curse", with!(ctx, |c, t: &str| c.actions.push(Action::LiftCurse { target: t.into() })));
    engine.register_fn("has_curse", with!(ctx, |c, name: &str| {
        let cursed = c.sheet().is_some_and(|s| crate::srd::conditions::buffs(&s.effects).any(|b| matches!(b, crate::srd::conditions::Buff::Curse { name: n, .. } if name.is_empty() || n == name)));
        cursed
    }));
}
