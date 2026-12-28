//! What a failed (or a made) saving throw does, and what ends it (SRD 5.2.1; `runtime/turns/features.rs` `lay_effect`,
//! `srd::Aftermath`): a grapple's restraint, a save repeated each turn or when hurt, second stages (Sleep Breath), what damage
//! ends (Turn Undead) or the end of the one who did it; what keeps a rage going; spells that act as they are cast; and what the
//! spells do for one round (a speed of 0, disadvantage, no opportunity attack).

use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::StatBlock;

use crate::common::{field, frames, until, Scratch};
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room, room_with};

/// The fighters of definition `id`, their stat block changed.
pub(crate) fn stats(p: &mut Project, id: &str, change: impl Fn(&mut StatBlock)) {
    p.db.characters.iter_mut().filter(|c| c.id == id).for_each(|c| change(c.stats.as_mut().unwrap()));
}

/// The goblin first in the order with one save action (`text`: its fields), the rats last.
pub(crate) fn goblin_with(text: &str) -> impl Fn(&mut Project) {
    let action: rustpg_engine::srd::StatAction = ron::from_str(&format!("(name: \"Trick\", range_ft: 30, save: Con, dc: 99, {text})")).unwrap();
    move |p: &mut Project| {
        stats(p, "goblin", |s| (s.initiative, s.actions) = (Some(60), vec![action.clone()]));
        stats(p, "giant-rat", |s| s.initiative = Some(-60));
    }
}

/// The goblin fights hand to hand only (a bow shot at arm's length has disadvantage by itself), with 299 hit points; the rats
/// stay where they are.
pub(crate) fn alone(p: &mut Project) {
    stats(p, "goblin", |s| {
        s.attacks.retain(|a| a.range_ft == 0);
        s.hp = 299;
    });
    stats(p, "giant-rat", |s| (s.speed_ft, s.initiative) = (1, Some(-90)));
}

/// The last attack roll of the goblin in the log.
pub(crate) fn gobs_attack(g: &mut Game) -> String {
    log(g).split(" | ").filter(|x| x.starts_with("Goblin Archer > ") && x.contains("d20")).last().unwrap_or_default().to_string()
}

/// Two dice were rolled for an attack (its line of the log).
pub(crate) fn two_dice(line: &str) -> bool {
    line.split("d20 (").nth(1).and_then(|x| x.split(')').next()).is_some_and(|x| x.contains('/'))
}

/// The hero's conditions, in the order they came.
pub(crate) fn hero(g: &Game) -> Vec<&'static str> {
    g.world.hero.effects.iter().filter_map(|a| a.condition.map(|c| c.id())).collect()
}

pub(crate) fn log(g: &mut Game) -> String {
    g.turn_command("log 400")
}

/// The effects of the goblin alone.
pub(crate) fn on_gob(g: &Game) -> String {
    npc_effects(g).split('"').filter(|x| x.starts_with("Gob:")).collect()
}

#[test]
fn a_grapples_restraint_ends_with_it_and_a_web_with_an_escape() {
    if !crate::common::start("failed_saves::a_grapples_restraint_ends_with_it_and_a_web_with_an_escape", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (what, all) in [("condition: Some(Grappled), escape_dc: 2, per_day: 1, after: (also: [Restrained])", vec!["grappled", "restrained"]), ("condition: Some(Restrained), escape_dc: 2, per_day: 1", vec!["restrained"])] {
        let tmp = Scratch::new("saves_grapple");
        let mut game = room_with(&tmp, "wizard", 5, &[], 300, goblin_with(what));
        let g = &mut game;
        my_turn(g);
        assert_eq!(hero(g), all, "{}", log(g));
        // (Longer than a round: until it ends.)
        for _ in 0..3 {
            next_turn(g);
            assert_eq!(hero(g), all, "{}", log(g));
        }
        // Escaping takes the action (Grapple does it for one who is held), and ends all of it.
        assert_eq!(g.turn_command("action grapple"), "ok");
        frames(g, 4);
        assert!(hero(g).is_empty(), "{:?} {}", hero(g), log(g));
    }
}

#[test]
fn a_save_is_repeated_each_turn_or_when_hurt() {
    if !crate::common::start("failed_saves::a_save_is_repeated_each_turn_or_when_hurt", 640, 360, 1.0 / 20.0) {
        return;
    }
    // A minute at most, the save again at each turn's end; what comes with it goes with it.
    let tmp = Scratch::new("saves_repeat");
    let mut game = room_with(&tmp, "wizard", 5, &[], 300, goblin_with("condition: Some(Frightened), rounds: 10, per_day: 1, after: (also: [Poisoned], repeat: true)"));
    let g = &mut game;
    my_turn(g);
    for turn in 1..=10 {
        assert_eq!(hero(g), ["frightened", "poisoned"], "turn {turn}: {}", log(g));
        next_turn(g);
    }
    assert!(hero(g).is_empty() && log(g).matches("Trick holds").count() > 5, "{:?} {}", hero(g), log(g));
    // An aboleth's domination: no save on a turn, one when hurt, and it is over when the aboleth is.
    let tmp = Scratch::new("saves_hurt");
    let mut game = room_with(&tmp, "monk", 5, &[], 300, |p| {
        goblin_with("condition: Some(Charmed), per_day: 1, after: (repeat_hurt: true, lasts_while: Alive)")(p);
        // (Its own blows hurt no one, the rats' always land.)
        stats(p, "goblin", |s| (s.hp, s.attacks[0].bonus) = (1, -50));
        stats(p, "giant-rat", |s| s.attacks[0].bonus = 50);
    });
    let g = &mut game;
    my_turn(g);
    assert!(hero(g) == ["charmed"] && !log(g).contains("Trick holds"), "{}", log(g));
    for _ in 0..3 {
        next_turn(g);
    }
    assert!(hero(g).contains(&"charmed") && log(g).contains("Trick holds"), "the rats' bites: {}", log(g));
    // (The charmed can't strike it: something else kills it.)
    g.console_command(r#"heal_character("Gob", -50)"#);
    frames(g, 4);
    assert!(g.status().contains("Gobx:0/1"), "it is dead: {} {}", g.status().split(" combat=").nth(1).unwrap_or_default().chars().take(300).collect::<String>(), log(g));
    next_turn(g);
    assert!(!hero(g).contains(&"charmed"), "{}", log(g));
    // A harpy's song: held by its concentration.
    let tmp = Scratch::new("saves_song");
    let mut game = room_with(&tmp, "monk", 5, &[], 300, |p| {
        goblin_with("condition: Some(Charmed), per_day: 1, concentration: true, after: (repeat: true)")(p);
        stats(p, "goblin", |s| s.hp = 300);
    });
    let g = &mut game;
    my_turn(g);
    next_turn(g);
    next_turn(g);
    assert_eq!(hero(g), ["charmed"], "{}", log(g));
    g.console_command(r#"apply_condition("Gob", "stunned", 60)"#);
    frames(g, 4);
    assert!(hero(g).is_empty(), "the singer can't concentrate: {}", log(g));
}

#[test]
fn a_breath_has_its_second_stage() {
    if !crate::common::start("failed_saves::a_breath_has_its_second_stage", 640, 360, 1.0 / 20.0) {
        return;
    }
    // Paralyzing Breath: incapacitated, then paralyzed, the saves going on.
    let tmp = Scratch::new("saves_breath");
    let mut game = room_with(&tmp, "wizard", 5, &[], 300, goblin_with("condition: Some(Incapacitated), rounds: 10, per_day: 1, after: (repeat: true, then: Some(Paralyzed), then_repeats: true)"));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["incapacitated"], "{}", log(g));
    assert_eq!(g.turn_command("end"), "ok");
    assert_eq!(hero(g), ["paralyzed"], "{}", log(g));
    // (Its turns pass by themselves; the save again at the end of each.)
    let mut again = false;
    for _ in 0..2000 {
        frames(g, 1);
        again |= log(g).contains("Trick holds");
    }
    assert!(again, "{}", log(g));
    // Sleep Breath: then unconscious, until it is hurt. (The rats' bites always land; the goblin's never.)
    let tmp = Scratch::new("saves_sleep");
    let mut game = room_with(&tmp, "wizard", 5, &[], 300, |p| {
        goblin_with("condition: Some(Incapacitated), rounds: 10, per_day: 1, after: (repeat: true, then: Some(Unconscious), hurt_ends: true)")(p);
        stats(p, "goblin", |s| s.attacks[0].bonus = -50);
        stats(p, "giant-rat", |s| (s.attacks[0].bonus, s.speed_ft) = (50, 5));
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["incapacitated"], "{}", log(g));
    assert_eq!(g.turn_command("end"), "ok");
    assert!(hero(g).contains(&"unconscious"), "{:?} {}", hero(g), log(g));
    g.console_command(r#"heal_character("player", -1)"#);
    frames(g, 4);
    assert!(!hero(g).contains(&"unconscious") && !hero(g).contains(&"incapacitated"), "{:?} {}", hero(g), log(g));
    // Failed by five or more: a homunculus's bite.
    let tmp = Scratch::new("saves_worse");
    let mut game = room_with(&tmp, "wizard", 5, &[], 300, goblin_with("condition: Some(Poisoned), rounds: 1, per_day: 1, after: (worse: [Poisoned, Unconscious], worse_rounds: 10)"));
    let g = &mut game;
    assert!(until(g, 4000, |g| hero(g).contains(&"unconscious")), "{}", log(g));
    let left = |g: &Game| g.world.hero.effects.iter().find(|a| a.condition.is_some_and(|c| c.id() == "poisoned")).and_then(|a| a.remaining);
    assert_eq!(left(g), Some(60.0), "{}", log(g));
}

#[test]
fn turned_undead_flee_until_they_are_hurt() {
    if !crate::common::start("failed_saves::turned_undead_flee_until_they_are_hurt", 640, 360, 1.0 / 20.0) {
        return;
    }
    let turned = |tmp: &Scratch| {
        let mut game = room_with(tmp, "cleric", 5, &["sacred-flame"], 300, |p| stats(p, "goblin", |s| s.creature_type = "undead".into()));
        my_turn(&mut game);
        assert_eq!(game.turn_command("class turn-undead"), "ok");
        frames(&mut game, 4);
        assert!(["frightened", "incapacitated"].iter().all(|c| on_gob(&game).contains(c)), "{}", npc_effects(&game));
        next_turn(&mut game);
        let l = log(&mut game);
        assert!(l.contains("walks away from the caster"), "{l}");
        game
    };
    let tmp = Scratch::new("saves_turned");
    let mut game = turned(&tmp);
    let g = &mut game;
    assert!(on_gob(g).contains("frightened"), "{}", npc_effects(g));
    assert_eq!(g.turn_command("cast sacred-flame Gob"), "ok");
    frames(g, 6);
    assert!(!on_gob(g).contains("frightened") && !on_gob(g).contains("incapacitated"), "hurt: {} {}", npc_effects(g), log(g));
    // The cleric can't act any more: it is over too.
    let tmp = Scratch::new("saves_turned2");
    let mut game = turned(&tmp);
    let g = &mut game;
    g.console_command(r#"apply_condition("player", "stunned", 6)"#);
    assert_eq!(g.turn_command("end"), "ok");
    frames(g, 2);
    assert!(!on_gob(g).contains("frightened"), "{} {}", npc_effects(g), log(g));
}

#[test]
fn a_presence_frightens_every_foe_and_an_oath_as_many_as_its_charisma() {
    if !crate::common::start("failed_saves::a_presence_frightens_every_foe_and_an_oath_as_many_as_its_charisma", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (class, act, cha, n) in [("barbarian", "intimidating-presence", 20, 3), ("paladin", "abjure-foes", 20, 3), ("paladin", "abjure-foes", 14, 2), ("paladin", "abjure-foes", 8, 1)] {
        let tmp = Scratch::new("saves_presence");
        let mut game = room_with(&tmp, class, 18, &[], 300, |p| ["goblin", "giant-rat"].iter().for_each(|id| stats(p, id, |s| s.abilities.0[4] = -20)));
        let g = &mut game;
        g.world.person.abilities.0[5] = cha;
        if class == "barbarian" {
            g.world.hero.class.as_mut().unwrap().subclass = "berserker".into();
        }
        // (The rats come near first.)
        my_turn(g);
        next_turn(g);
        next_turn(g);
        assert_eq!(g.turn_command(&format!("class {act} Gob")), "ok", "{act}");
        frames(g, 4);
        assert_eq!(npc_effects(g).matches("frightened").count(), n, "{act}, CHA {cha}: {} {}", npc_effects(g), log(g));
    }
}

#[test]
fn a_rage_goes_on_by_a_foes_save_or_a_bonus_action() {
    if !crate::common::start("failed_saves::a_rage_goes_on_by_a_foes_save_or_a_bonus_action", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("saves_rage");
    let mut game = room(&tmp, "barbarian", 5, &[], 300);
    let g = &mut game;
    let rages = |g: &Game| field(g, "class_fx").contains("player:rage");
    my_turn(g);
    assert_eq!(g.turn_command("class rage"), "ok");
    let spent = g.world.hero.spent.clone();
    assert_eq!(g.turn_command("class rage"), "Bonus action used");
    next_turn(g);
    // A shove makes the goblin roll a save.
    assert_eq!(g.turn_command("shove Gob"), "ok");
    frames(g, 4);
    next_turn(g);
    assert!(rages(g), "kept by the save: {} {}", field(g, "class_fx"), log(g));
    // A Bonus Action, no use of Rage spent.
    assert_eq!(g.turn_command("class rage"), "ok");
    assert_eq!(g.world.hero.spent, spent);
    next_turn(g);
    assert!(rages(g), "extended: {} {}", field(g, "class_fx"), log(g));
    assert_eq!(g.turn_command("end"), "ok");
    assert!(!rages(g), "nothing kept it: {}", field(g, "class_fx"));
}

#[test]
fn what_acts_as_it_is_cast_and_what_only_begins() {
    if !crate::common::start("failed_saves::what_acts_as_it_is_cast_and_what_only_begins", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (spell, at_once) in [("sunbeam", true), ("call-lightning", true), ("heat-metal", true), ("flaming-sphere", false), ("dragons-breath", false), ("flame-blade", false), ("produce-flame", false)] {
        let tmp = Scratch::new("saves_cast");
        let mut game = room_with(&tmp, "druid", 17, &[spell], 300, |p| {
            alone(p);
            // (In metal armor, which it can't drop.)
            stats(p, "goblin", |s| s.gear = vec!["Chain Mail".into()]);
        });
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok", "{spell}");
        frames(g, 12);
        assert_eq!(g.status().contains("299/299"), !at_once, "{spell}: {}", log(g));
        // Heat Metal: hampered until the caster's next turn.
        if spell == "heat-metal" {
            assert!(on_gob(g).contains("buff:heat-metal"), "{}", npc_effects(g));
            next_turn(g);
            assert!(!on_gob(g).contains("buff:heat-metal"), "{}", npc_effects(g));
            // (Two dice for each of its attacks between.)
            assert!(two_dice(&gobs_attack(g)), "{}", log(g));
        }
    }
}

#[test]
fn what_a_spell_does_for_one_round() {
    if !crate::common::start("failed_saves::what_a_spell_does_for_one_round", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("saves_round");
    let spells = ["power-word-stun", "flesh-to-stone", "ray-of-enfeeblement", "vicious-mockery", "starry-wisp", "ice-storm"];
    // (The goblin makes every Constitution save, no Wisdom one; the rats stay away.)
    let mut game = room_with(&tmp, "wizard", 20, &spells, 300, |p| {
        alone(p);
        stats(p, "goblin", |s| (s.abilities.0[2], s.initiative) = (90, Some(-60)));
    });
    let g = &mut game;
    let gob = |g: &Game| g.named_entity_tile("Gob");
    // Above 150 hit points Power Word Stun roots it for a round, a save against Flesh to Stone the same: the hero walks off,
    // the goblin can't follow until the hero's next turn has begun.
    for spell in ["power-word-stun", "flesh-to-stone"] {
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok");
        frames(g, 6);
        assert!(on_gob(g).contains(&format!("buff:{spell}")) && !on_gob(g).contains("stunned") && !on_gob(g).contains("restrained"), "{}", npc_effects(g));
        let at = gob(g);
        let away = if spell == "power-word-stun" { "move 1 9" } else { "move 1 5" };
        assert_eq!(g.turn_command(away), "ok");
        frames(g, 60);
        next_turn(g);
        assert_eq!(gob(g), at, "{spell}: it stood still: {}", log(g));
        assert!(!on_gob(g).contains("buff:"), "{}", npc_effects(g));
        next_turn(g);
        assert_ne!(gob(g), at, "{spell}: it walks again: {}", log(g));
    }
    // A disadvantage on its next attack roll, then gone: two dice in the log, one in the attack after it.
    for spell in ["ray-of-enfeeblement", "vicious-mockery"] {
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok");
        frames(g, 6);
        assert!(on_gob(g).contains(&format!("buff:{spell}")), "{} {}", npc_effects(g), log(g));
        next_turn(g);
        assert!(two_dice(&gobs_attack(g)) && !on_gob(g).contains(&format!("buff:{spell}")), "{spell}: {}", log(g));
    }
    // Starry Wisp: the invisible is seen.
    my_turn(g);
    g.console_command(r#"apply_condition("Gob", "invisible", 600)"#);
    assert!(field(g, "sight").contains("Gob:unseen"), "{}", field(g, "sight"));
    while !on_gob(g).contains("buff:starry-wisp") {
        assert_eq!(g.turn_command("cast starry-wisp Gob"), "ok");
        frames(g, 12);
        if !on_gob(g).contains("buff:starry-wisp") {
            next_turn(g);
        }
    }
    assert!(field(g, "sight").contains("Gob:clear"), "{}", field(g, "sight"));
    next_turn(g);
    assert!(on_gob(g).contains("buff:starry-wisp"), "through the next turn: {}", npc_effects(g));
    // Ice Storm's hail lies until the end of the caster's next turn.
    assert_eq!(g.turn_command("cast ice-storm 12 6"), "ok");
    frames(g, 12);
    assert!(field(g, "areas").starts_with("ice-storm:"), "{}", field(g, "areas"));
    next_turn(g);
    assert!(field(g, "areas").starts_with("ice-storm:"), "in the next turn: {}", field(g, "areas"));
    assert_eq!(g.turn_command("end"), "ok");
    assert_eq!(field(g, "areas"), "-", "over with it");
}

#[test]
fn a_shocked_foe_lets_you_go_and_a_monks_blow_slows_one_that_stands_it() {
    if !crate::common::start("failed_saves::a_shocked_foe_lets_you_go_and_a_monks_blow_slows_one_that_stands_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    // Shocking Grasp: walking off draws no opportunity attack; without it, it does.
    for (cast, struck) in [(true, false), (false, true)] {
        let tmp = Scratch::new("saves_shock");
        let mut game = room_with(&tmp, "wizard", 5, &["shocking-grasp"], 300, alone);
        let g = &mut game;
        my_turn(g);
        if cast {
            assert_eq!(g.turn_command("cast shocking-grasp Gob"), "ok");
            frames(g, 12);
            assert!(on_gob(g).contains("buff:shocking-grasp"), "{} {}", npc_effects(g), log(g));
        }
        assert_eq!(g.turn_command("move 1 6"), "ok");
        frames(g, 60);
        assert_eq!(log(g).contains("opportunity attack"), struck, "{}", log(g));
    }
    // Stunning Strike against one that makes its save: half its speed and the next attack against it with advantage.
    let tmp = Scratch::new("saves_monk");
    let mut game = room_with(&tmp, "monk", 5, &[], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| s.abilities.0[2] = 90);
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("attack Gob"), "ok");
    frames(g, 20);
    assert!(on_gob(g).matches("buff:").count() == 2 && !on_gob(g).contains("stunned"), "{} {}", npc_effects(g), log(g));
    assert_eq!(g.turn_command("class martial-arts-strike Gob"), "ok");
    frames(g, 20);
    let l = log(g);
    assert!(l.split(" | ").filter(|x| x.starts_with("Alex > Gob") && x.contains("d20")).last().is_some_and(two_dice), "{l} {}", field(g, "combat"));
    assert_eq!(on_gob(g).matches("buff:").count(), 1, "the advantage is spent, the slowness stays: {}", npc_effects(g));
    next_turn(g);
    assert_eq!(on_gob(g).matches("buff:").count(), 0, "{}", npc_effects(g));
}
