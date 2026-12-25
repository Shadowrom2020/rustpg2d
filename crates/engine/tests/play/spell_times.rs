//! How long a spell lasts and what ends a caster's concentration (SRD 5.2.1; `runtime/turns/casting.rs` `spells_run`,
//! `runtime/spells.rs`): in a fight its rounds are counted on its caster's turns, whoever has the effect; what holds "until
//! the end of your next turn" lasts through that turn, a minute is ten rounds. Being incapacitated for a moment, a ritual and
//! another concentration spell end the concentration. (Shield's one round: `fight_answers.rs`.)

use rustpg_engine::runtime::Game;

use crate::common::{field, frames, Scratch};
use crate::party_concentration;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room};

/// Seconds left of the hero's concentration (0: none).
fn conc(g: &Game) -> f32 {
    g.world.hero.concentration.as_ref().map_or(0.0, |c| c.1)
}

/// The hero's own effects of `spell`.
fn on_hero(g: &Game, spell: &str) -> bool {
    g.world.hero.effects.iter().any(|a| a.source.starts_with(spell))
}

#[test]
fn a_minute_is_ten_rounds_on_the_caster_and_on_a_foe() {
    if !crate::common::start("spell_times::a_minute_is_ten_rounds_on_the_caster_and_on_a_foe", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_minute");
    let mut game = room(&tmp, "cleric", 5, &["bane", "shield-of-faith"], 300);
    let g = &mut game;
    // (Its attacks come to nothing: the concentration holds.)
    my_turn(g);
    assert_eq!(g.turn_command("cast bane Gob"), "ok");
    frames(g, 4);
    assert_eq!(conc(g), 60.0);
    for turn in 2..=10 {
        next_turn(g);
        assert!(conc(g) == 60.0 - 6.0 * (turn - 1) as f32 && npc_effects(g).contains("buff:bane"), "the hero's turn {turn}: {} s, {}", conc(g), npc_effects(g));
    }
    next_turn(g);
    assert!(conc(g) == 0.0 && !npc_effects(g).contains("buff:bane"), "over as the eleventh begins: {} s, {}", conc(g), npc_effects(g));
    // On the caster itself the same (Shield of Faith is ten minutes: a hundred rounds; so its first ones).
    assert_eq!(g.turn_command("cast shield-of-faith player"), "ok");
    frames(g, 4);
    let left = |g: &Game| g.world.hero.effects.iter().find(|a| a.source.starts_with("shield-of-faith")).and_then(|a| a.remaining);
    assert_eq!((left(g), conc(g)), (Some(600.0), 600.0));
    next_turn(g);
    assert_eq!((left(g), conc(g)), (Some(594.0), 594.0));
}

#[test]
fn until_the_end_of_your_next_turn_lasts_through_that_turn() {
    if !crate::common::start("spell_times::until_the_end_of_your_next_turn_lasts_through_that_turn", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_next_turn");
    let mut game = room(&tmp, "wizard", 5, &["color-spray"], 300);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast color-spray Gob"), "ok");
    frames(g, 4);
    assert!(npc_effects(g).contains("blinded"), "{}", npc_effects(g));
    // (Through the goblin's own turn and the hero's next one; over once that has ended, before the goblin's.)
    next_turn(g);
    assert!(npc_effects(g).contains("blinded"), "in the hero's next turn: {}", npc_effects(g));
    let g2 = g.turn_command("end");
    assert!(g2 == "ok" && !npc_effects(g).contains("blinded"), "its end ends it: {}", npc_effects(g));
}

#[test]
fn a_moments_incapacity_a_ritual_and_another_spell_end_a_concentration() {
    if !crate::common::start("spell_times::a_moments_incapacity_a_ritual_and_another_spell_end_a_concentration", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_conc");
    let mut game = party_concentration::room(&tmp);
    let g = &mut game;
    let hold = |g: &mut Game| {
        assert_eq!(g.cast_out_of_fight("blur", None, true), Ok(()));
        frames(g, 2);
        assert!(conc(g) > 0.0 && on_hero(g, "blur@"), "{}", g.status());
    };
    // Stunned and well again within one event: no frame saw it, the spell is lost all the same.
    for c in ["stunned", "paralyzed", "unconscious", "incapacitated", "petrified"] {
        hold(g);
        g.console_command(&format!(r#"apply_condition("player", "{c}", 60); remove_condition("player", "{c}")"#));
        frames(g, 4);
        assert!(conc(g) == 0.0 && !on_hero(g, "blur@"), "{c}: {}", g.status());
    }
    // Poisoned is not incapacitated.
    hold(g);
    g.console_command(r#"apply_condition("player", "poisoned", 60); remove_condition("player", "poisoned")"#);
    frames(g, 4);
    assert!(conc(g) > 0.0, "{}", g.status());
    // Another concentration spell.
    assert_eq!(g.cast_out_of_fight("expeditious-retreat", None, true), Ok(()));
    frames(g, 2);
    assert!(!on_hero(g, "blur@") && field(g, "concentration").starts_with("expeditious-retreat"), "{}", g.status());
    // A ritual: ten minutes of casting take concentration, whether the spell itself does (Detect Magic) or not.
    g.world.hero.class = Some(rustpg_engine::classes::HeroClass { class: "wizard".into(), level: 5, ..Default::default() });
    g.world.hero.level = 5;
    for (ritual, then) in [("comprehend-languages", "-"), ("detect-magic", "detect-magic")] {
        // (An hour's: the ten minutes alone don't end it.)
        g.world.hero.spells.insert(ritual.into());
        hold(g);
        g.world.hero.concentration.as_mut().unwrap().1 = 3600.0;
        g.world.hero.effects.iter_mut().filter(|a| a.source == "blur@player").for_each(|a| a.remaining = Some(3600.0));
        let slots = g.world.hero.slots_spent;
        assert_eq!(g.cast_out_of_fight(ritual, None, false), Ok(()), "{ritual}");
        frames(g, 2);
        assert_eq!(g.world.hero.slots_spent, slots, "{ritual}: as a ritual, without a slot");
        assert!(!on_hero(g, "blur@"), "{ritual}: Blur is over: {}", g.status());
        assert!(field(g, "concentration").starts_with(then), "{ritual}: {}", field(g, "concentration"));
    }
}
