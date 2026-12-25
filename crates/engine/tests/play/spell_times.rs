//! How long a spell lasts and what ends a caster's concentration (SRD 5.2.1; `runtime/turns/casting.rs` `rounds_run`,
//! `runtime/spells.rs`): in a fight its rounds are counted on its caster's turns, whoever has the effect; what holds "until
//! the end of your next turn" lasts through that turn, "until the start of" ends before it (`LastsUntil`), a minute is ten
//! rounds; the same for class features (Stunning Strike, Turn Undead, a rage) and what monsters do, also once they are dead. Being incapacitated for a moment, a ritual and
//! another concentration spell end the concentration. (Shield's one round: `fight_answers.rs`.)

use rustpg_engine::runtime::Game;

use crate::common::{field, frames, Scratch};
use crate::party_concentration;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room, room_with};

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

/// A fighter of the room by its definition, its stat block changed.
fn stats(p: &mut rustpg_engine::project::Project, id: &str, change: impl Fn(&mut rustpg_engine::srd::StatBlock)) {
    p.db.characters.iter_mut().filter(|c| c.id == id).for_each(|c| change(c.stats.as_mut().unwrap()));
}

/// Who acts now (`player`, a character's key).
fn acting(g: &Game) -> String {
    field(g, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

fn hero_has(g: &Game, c: &str) -> bool {
    g.world.hero.effects.iter().any(|a| a.condition.is_some_and(|x| x.id() == c))
}

#[test]
fn until_the_start_of_your_next_turn_ends_before_that_turn() {
    if !crate::common::start("spell_times::until_the_start_of_your_next_turn_ends_before_that_turn", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_start");
    let mut game = room(&tmp, "wizard", 17, &["ray-of-frost", "sunbeam", "conjure-fey"], 300);
    let g = &mut game;
    for (spell, what) in [("ray-of-frost", "buff:ray-of-frost"), ("sunbeam", "blinded"), ("conjure-fey", "frightened")] {
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok", "{spell}");
        frames(g, 6);
        // (Sunbeam's casting begins the spell; the beam is its use on a later turn.)
        if spell == "sunbeam" {
            next_turn(g);
            assert_eq!(g.turn_command("cast sunbeam Gob slot 0"), "ok");
            frames(g, 6);
        }
        assert!(npc_effects(g).contains(what), "{spell}: {}", npc_effects(g));
        next_turn(g);
        assert!(!npc_effects(g).contains(what), "{spell} is over as the caster's turn begins: {}", npc_effects(g));
    }
}

#[test]
fn a_stunning_strike_ends_as_the_monks_next_turn_begins() {
    if !crate::common::start("spell_times::a_stunning_strike_ends_as_the_monks_next_turn_begins", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_stun");
    let mut game = room(&tmp, "monk", 5, &[], 300);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("attack Gob"), "ok");
    frames(g, 20);
    assert!(npc_effects(g).contains("stunned"), "{} {}", npc_effects(g), g.turn_command("log 10"));
    next_turn(g);
    assert!(!npc_effects(g).contains("stunned"), "{}", npc_effects(g));
}

#[test]
fn a_minute_of_a_class_feature_is_ten_rounds_of_its_user() {
    if !crate::common::start("spell_times::a_minute_of_a_class_feature_is_ten_rounds_of_its_user", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (class, level, act) in [("cleric", 5, "turn-undead"), ("barbarian", 14, "intimidating-presence")] {
        let tmp = Scratch::new("times_feature");
        let undead = |p: &mut rustpg_engine::project::Project| stats(p, "goblin", |s| s.creature_type = "undead".into());
        let mut game = room_with(&tmp, class, level, &[], 300, undead);
        let g = &mut game;
        if class == "barbarian" {
            g.world.hero.class.as_mut().unwrap().subclass = "berserker".into();
        }
        my_turn(g);
        assert_eq!(g.turn_command(&format!("class {act} Gob")), "ok", "{act}");
        frames(g, 4);
        for turn in 2..=10 {
            next_turn(g);
            assert!(npc_effects(g).contains("frightened"), "{act}, turn {turn}: {}", npc_effects(g));
        }
        // (The goblin's wisdom of 1 never makes the save it repeats: Intimidating Presence.)
        let log = g.turn_command("log 400");
        assert_eq!(log.matches("Intimidating Presence holds").count() >= 5, act == "intimidating-presence", "{log}");
        next_turn(g);
        assert!(!npc_effects(g).contains("frightened"), "{act}, over as the eleventh begins: {}", npc_effects(g));
    }
}

#[test]
fn a_rage_lasts_until_the_end_of_the_next_turn() {
    if !crate::common::start("spell_times::a_rage_lasts_until_the_end_of_the_next_turn", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_rage");
    let mut game = room(&tmp, "barbarian", 5, &[], 300);
    let g = &mut game;
    let rages = |g: &Game| field(g, "class_fx").contains("player:rage");
    my_turn(g);
    assert_eq!(g.turn_command("class rage"), "ok");
    assert!(rages(g), "{}", field(g, "class_fx"));
    next_turn(g);
    assert!(rages(g), "begun without an attack, it lasts through the next turn: {}", field(g, "class_fx"));
    assert_eq!(g.turn_command("attack Gob"), "ok");
    frames(g, 20);
    next_turn(g);
    assert!(rages(g), "kept by the attack: {}", field(g, "class_fx"));
    assert_eq!(g.turn_command("end"), "ok");
    assert!(!rages(g), "a turn without one ends it, not the next one's beginning: {}", field(g, "class_fx"));
}

/// The goblin (first in the order, then the hero, then the rats) breathes a poison once: gone when its `until` says, and a
/// dead goblin's poison runs its rounds on the turns it would have had.
#[test]
fn what_a_monster_does_ends_on_the_turn_its_words_name() {
    if !crate::common::start("spell_times::what_a_monster_does_ends_on_the_turn_its_words_name", 640, 360, 1.0 / 20.0) {
        return;
    }
    let breath = |more: &str, hp: i32| {
        let action = ron::from_str(&format!(r#"(name: "Breath", range_ft: 30, save: Con, dc: 99, condition: Some(Poisoned), per_day: 1, {more})"#)).unwrap();
        move |p: &mut rustpg_engine::project::Project| {
            stats(p, "goblin", |s| (s.initiative, s.hp, s.actions) = (Some(60), hp, vec![rustpg_engine::srd::StatAction::clone(&action)]));
            stats(p, "giant-rat", |s| s.initiative = Some(-60));
        }
    };
    // (In the hero's first turn, the rats' after it, the goblin's second, the hero's second.)
    for (until_, held) in [("SourceStart", [true, true, false, false]), ("SourceEnd", [true, true, true, false]), ("TargetStart", [false; 4]), ("TargetEnd", [true, false, false, false])] {
        let tmp = Scratch::new("times_monster");
        let mut game = room_with(&tmp, "wizard", 5, &[], 300, breath(&format!("rounds: 1, until: {until_}"), 300));
        let g = &mut game;
        my_turn(g);
        let mut seen = vec![hero_has(g, "poisoned")];
        assert!(field(g, "combat").contains("1:player:"), "{until_}: the goblin, then the hero: {} {}", field(g, "combat"), g.turn_command("log 40"));
        assert_eq!(g.turn_command("end"), "ok");
        seen.push(hero_has(g, "poisoned"));
        assert!(crate::common::until(g, 4000, |g| acting(g) == "Gob"), "{}", field(g, "combat"));
        seen.push(hero_has(g, "poisoned"));
        my_turn(g);
        seen.push(hero_has(g, "poisoned"));
        assert_eq!(seen, held, "{until_}: {}", g.turn_command("log 30"));
    }
    // What its hit does (`on_hit`) likewise: through the rats' turns, or no longer than the hero's own.
    for (until_, held) in [("SourceStart", true), ("TargetEnd", false)] {
        let attack = format!(r#"(name: "Claw", bonus: 60, dice: "1", reach_ft: 5, on_hit: [(condition: Some(Poisoned), rounds: 1, until: {until_})])"#);
        let tmp = Scratch::new("times_hit");
        let mut game = room_with(&tmp, "wizard", 5, &[], 300, |p| {
            stats(p, "goblin", |s| (s.initiative, s.attacks) = (Some(60), vec![ron::from_str(&attack).unwrap()]));
            stats(p, "giant-rat", |s| s.initiative = Some(-60));
        });
        let g = &mut game;
        my_turn(g);
        assert!(hero_has(g, "poisoned"), "{until_}: {}", g.turn_command("log 30"));
        assert_eq!(g.turn_command("end"), "ok");
        assert_eq!(hero_has(g, "poisoned"), held, "{until_}: {}", g.turn_command("log 30"));
    }
    let tmp = Scratch::new("times_dead");
    let mut game = room_with(&tmp, "monk", 5, &[], 300, breath("rounds: 3", 1));
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("attack Gob"), "ok");
    frames(g, 20);
    assert_eq!(g.turn_command("pick 0"), "ok", "killed, not knocked out");
    frames(g, 4);
    assert!(field(g, "combat").contains("x:0/1"), "the goblin is dead: {}", field(g, "combat"));
    for turn in 1..=4 {
        assert_eq!(hero_has(g, "poisoned"), turn < 4, "the hero's turn {turn}: {}", g.status());
        next_turn(g);
    }
}

#[test]
fn a_spells_shape_and_its_creatures_count_on_the_casters_turns() {
    if !crate::common::start("spell_times::a_spells_shape_and_its_creatures_count_on_the_casters_turns", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("times_shapes");
    // (Polymorph for two rounds here, a spirit for three.)
    let short = |p: &mut rustpg_engine::project::Project| {
        for (id, n) in [("polymorph", 2), ("giant-insect", 3)] {
            p.db.spells.iter_mut().filter(|s| s.id == id).for_each(|s| (s.duration_rounds, s.concentration) = (n, false));
        }
    };
    let mut game = room_with(&tmp, "druid", 11, &["polymorph", "giant-insect"], 300, short);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast polymorph Gob"), "ok");
    frames(g, 4);
    assert!(field(g, "shape").starts_with("goblin>"), "{}", field(g, "shape"));
    next_turn(g);
    assert!(field(g, "shape").starts_with("goblin>"), "the second turn: {}", field(g, "shape"));
    assert_eq!(g.turn_command("cast giant-insect 3 8"), "ok");
    frames(g, 4);
    assert!(field(g, "summons").contains(":18s"), "{}", field(g, "summons"));
    next_turn(g);
    assert_eq!(field(g, "shape"), "-", "two rounds of the caster's: over as the third turn begins");
    assert!(field(g, "summons").contains(":12s"), "{}", field(g, "summons"));
    next_turn(g);
    assert!(field(g, "summons").contains(":6s"), "{}", field(g, "summons"));
    next_turn(g);
    assert_eq!(field(g, "summons"), "-");
}
