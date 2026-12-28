//! Script functions: the hero (or whoever set the event off): place, hit points, race, faith, factions, achievements (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    engine.register_fn("player_hp", with!(ctx, |c| c.speaker.as_ref().map_or(c.world.hero.hp.unwrap_or(0) as i64, |s| s.hp as i64)));
    engine.register_fn("player_name", with!(ctx, |c| c.world.person.name.clone()));
    // The player (position in tiles, updated every frame).
    engine.register_fn("player_x", with!(ctx, |c| c.player.x as f64));
    engine.register_fn("player_y", with!(ctx, |c| c.player.y as f64));
    engine.register_fn("player_max_hp", with!(ctx, |c| c.speaker.as_ref().map_or(c.player.max_hp, |s| s.max_hp) as i64));
    engine.register_fn("player_facing", with!(ctx, |c| match c.player.facing {
        Facing::Up => "up",
        Facing::Down => "down",
        Facing::Left => "left",
        Facing::Right => "right",
    }
    .to_string()));
    engine.register_fn("is_sneaking", with!(ctx, |c| c.player.sneaking));
    engine.register_fn("player_sex", with!(ctx, |c| c.speaker.as_ref().map_or(c.world.person.sex, |s| s.sex).key().to_string()));
    engine.register_fn("player_race", with!(ctx, |c| c.speaker.as_ref().map_or(&c.world.person.race, |s| &s.race).clone()));
    // Alignment and gods (0.42, `alignment.rs`, `gods.rs`).
    // (Whoever set the event off: a party member's own, its stat block's.)
    fn alignment_of(c: &Ctx) -> crate::alignment::Alignment {
        c.speaker.as_ref().map_or(c.world.person.alignment, |s| s.alignment)
    }
    engine.register_fn("alignment", with!(ctx, |c| alignment_of(&c).id().to_string()));
    engine.register_fn("alignment_law", with!(ctx, |c| alignment_of(&c).law().map_or("", |l| l.id()).to_string()));
    engine.register_fn("alignment_morality", with!(ctx, |c| alignment_of(&c).morality().map_or("", |m| m.id()).to_string()));
    engine.register_fn("alignment_is", with!(ctx, |c, test: &str| match crate::alignment::parse_test(test) {
        Some((law, morality)) => crate::alignment::matches(alignment_of(&c), &law, &morality),
        None => {
            crate::say!(Script, "alignment_is: no alignment test '{test}'");
            false
        }
    }));
    engine.register_fn("set_alignment", with!(ctx, |c, text: &str| match crate::alignment::Alignment::parse(text) {
        Some(a) => c.actions.push(Action::SetAlignment { law: a.law(), morality: a.morality() }),
        None => crate::say!(Script, "set_alignment: no alignment '{text}'"),
    }));
    engine.register_fn("set_alignment_law", with!(ctx, |c, text: &str| match crate::alignment::Law::parse(text) {
        Some(l) => c.actions.push(Action::SetAlignment { law: Some(l), morality: None }),
        None => crate::say!(Script, "set_alignment_law: not lawful, neutral or chaotic: '{text}'"),
    }));
    engine.register_fn("set_alignment_morality", with!(ctx, |c, text: &str| match crate::alignment::Morality::parse(text) {
        Some(m) => c.actions.push(Action::SetAlignment { law: None, morality: Some(m) }),
        None => crate::say!(Script, "set_alignment_morality: not good, neutral or evil: '{text}'"),
    }));
    // (A party member who set the event off worships no god of its own.)
    engine.register_fn("god", with!(ctx, |c| if c.speaker.is_some() { String::new() } else { c.world.person.god.clone() }));
    engine.register_fn("worships", with!(ctx, |c, id: &str| c.speaker.is_none() && !c.world.person.god.is_empty() && (id.is_empty() || c.world.person.god == id)));
    engine.register_fn("set_god", with!(ctx, |c, id: &str| c.actions.push(Action::SetGod { god: id.into() })));
    engine.register_fn("god_alignment", with!(ctx, |c, id: &str| c.gods.iter().find(|g| g.0 == id).map_or(String::new(), |g| g.1.id().to_string())));
    engine.register_fn("knows_language", with!(ctx, |c, id: &str| c.world.knows_language(id)));
    engine.register_fn("has_resistance", with!(ctx, |c, kind: &str| c.world.person.resistances.contains(kind.trim())));
    engine.register_fn("background", with!(ctx, |c| c.world.person.background.clone()));
    engine.register_fn("race_choice", with!(ctx, |c, id: &str| c.world.person.choices.get(id).map_or(rhai::Array::new(), |v| v.iter().map(|s| Dynamic::from(s.clone())).collect())));
    engine.register_fn("player_faction", with!(ctx, |c| c.player.faction.clone()));
    engine.register_fn("carry", with!(ctx, |c, t: &str, prop: &str| c.actions.push(Action::Carry { target: t.into(), prop: prop.into() })));
    engine.register_fn("stop_carrying", with!(ctx, |c, t: &str| c.actions.push(Action::Carry { target: t.into(), prop: String::new() })));
    engine.register_fn("player_carrying", with!(ctx, |c| c.world.person.carrying.clone()));
    engine.register_fn("standing", with!(ctx, |c, f: &str| c.world.story.standing.get(f).copied().unwrap_or_else(|| c.factions.base_standing(&c.player.faction, f)) as i64));
    engine.register_fn("change_standing", with!(ctx, |c, f: &str, amount: i64| c.actions.push(Action::ChangeStanding { faction: f.into(), amount: amount as i32 })));
    // Faction membership: "player", "self" (also SELF) or a name on this map.
    engine.register_fn("set_faction", with!(ctx, |c, t: &str, f: &str| c.actions.push(Action::SetFaction { target: t.into(), faction: f.into() })));
    engine.register_fn("faction_of", with!(ctx, |c, t: &str| match t {
        "player" => c.player.faction.clone(),
        "" | "self" => c.owner.and_then(|u| c.character_factions.iter().find(|ch| ch.0 == u)).map_or(String::new(), |ch| ch.2.clone()),
        name => c.character_factions.iter().find(|ch| ch.1 == name).map_or(String::new(), |ch| ch.2.clone()),
    }));
    engine.register_fn("faction_of", with!(ctx, |c, uid: i64| c.character_factions.iter().find(|ch| ch.0 as i64 == uid).map_or(String::new(), |ch| ch.2.clone())));
    engine.register_fn("is_female", with!(ctx, |c| c.speaker.as_ref().map_or(c.world.person.sex, |s| s.sex) == crate::state::Sex::Female));
    engine.register_fn("is_male", with!(ctx, |c| c.speaker.as_ref().map_or(c.world.person.sex, |s| s.sex) == crate::state::Sex::Male));
    // (Typed, so they win over Rhai's own `sleep(seconds)`, which would pause the script.)
    engine.register_fn("sleep", with!(ctx, |c, hours: i64| c.actions.push(Action::Sleep { hours: hours as f32 })));
    engine.register_fn("sleep", with!(ctx, |c, hours: f64| c.actions.push(Action::Sleep { hours: hours as f32 })));
    engine.register_fn("is_sitting", with!(ctx, |c| c.player.pose == "sit"));
    engine.register_fn("is_sleeping", with!(ctx, |c| c.player.sleeping || c.player.pose == "lie"));
    engine.register_fn("unlock_achievement", with!(ctx, |c, id: &str| c.actions.push(Action::UnlockAchievement { id: id.into() })));
    engine.register_fn("achievement_unlocked", with!(ctx, |c, id: &str| c.achievements.contains(id)));
    engine.register_fn("heal", with!(ctx, |c, n: i64| c.actions.push(Action::Heal { amount: n as i32 })));
}
