//! What a spell makes somebody do and what comes after its first blow (SRD 5.2.1; the blocks and the spells are the starter library's
//! own): Command's five words, Chromatic Orb's leaps, Acid Arrow's and Vitriolic Sphere's later damage, Arcane Hand's five things to do,
//! Bestow Curse's curses, Calm Emotions' indifference, the breach in a Wall of Ice, Hellish Rebuke against a spell.

use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::conditions::Buff;
use rustpg_engine::srd::{Abilities, StatAction};

use crate::areas_and_counts::saves;
use crate::common::{field, frames, until, Scratch};
use crate::enemies_and_slots::{cast, casting};
use crate::failed_saves::{alone, log, stats, two_dice};
use crate::monster_tricks::held;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("words_and_leaps::{name}"), 640, 360, 1.0 / 20.0)
}

/// The tile a character stands on.
fn at(g: &Game, name: &str) -> (i32, i32) {
    let (x, y) = g.named_entity_tile(name).unwrap_or_else(|| panic!("no {name}"));
    (x.floor() as i32, y.floor() as i32)
}

/// The lines of the log that hold every one of `what`.
fn lines(g: &mut Game, what: &[&str]) -> Vec<String> {
    log(g).split(" | ").filter(|l| what.iter().all(|w| l.contains(w))).map(str::to_string).collect()
}

/// A wizard of level 20 with `spells` among foes that walk (30 ft), fail their saves (every score 1) and always hit.
fn walkers(tmp: &Scratch, spells: &[&str]) -> Game {
    let mut game = room_with(tmp, "wizard", 20, spells, 900, |p| {
        held(p);
        for id in ["goblin", "giant-rat"] {
            stats(p, id, |s| {
                (s.abilities, s.speed_ft, s.hp) = (Abilities([1; 6]), 30, 900);
                s.attacks.iter_mut().for_each(|a| a.bonus = 90);
            });
        }
    });
    my_turn(&mut game);
    game
}

#[test]
fn a_command_is_followed_to_the_word() {
    if !start("a_command_is_followed_to_the_word") {
        return;
    }
    let word = |who: &str, w: &str| {
        let tmp = Scratch::new("command");
        let mut game = walkers(&tmp, &["command"]);
        let g = &mut game;
        let (before, from) = (log(g).len(), at(g, who));
        for _ in 0..8 {
            g.world.hero.slots_spent = [0; 9];
            cast(g, &format!("command {who} mode {w}"));
            if npc_effects(g).contains("buff:command") {
                break;
            }
            next_turn(g);
        }
        assert!(npc_effects(g).contains("buff:command"), "{w}: {}", npc_effects(g));
        let from = if from == at(g, who) { from } else { at(g, who) };
        next_turn(g);
        let l = log(g)[before.min(log(g).len())..].to_string();
        let end = l.split("Command").last().unwrap_or_default().to_string();
        (from, at(g, who), end, npc_effects(g))
    };
    // "Halt. On its turn, the target doesn't move and takes no action or Bonus Action."
    let (a, b, l, e) = word("Gob", "Halt");
    assert!(a == b && !l.contains("Goblin Archer > ") && !e.contains("buff:command"), "{a:?} {b:?} {l} {e}");
    // "Grovel. The target has the Prone condition and then ends its turn."
    let (a, b, l, e) = word("Gob", "Grovel");
    assert!(a == b && !l.contains("Goblin Archer > ") && e.contains("Gob:prone"), "{l} {e}");
    // "Flee. The target spends its turn moving away from you by the fastest available means."
    let (a, b, l, _) = word("Gob", "Flee");
    assert!(b.0 - a.0 >= 5 && !l.contains("Goblin Archer > "), "{a:?} {b:?} {l}");
    // "Approach. The target moves toward you by the shortest and most direct route, ending its turn if it moves within 5 feet of you."
    let (_, b, l, _) = word("RatB", "Approach");
    assert!((b.0 - 3).abs().max((b.1 - 6).abs()) <= 1, "{b:?} {l}");
    // "Drop. The target drops whatever it is holding and then ends its turn."
    let (a, b, l, _) = word("Gob", "Drop");
    assert!(a == b && !l.contains("Goblin Archer > ") && l.contains("drop"), "{l}");
}

#[test]
fn a_chromatic_orb_leaps_when_two_dice_match() {
    if !start("a_chromatic_orb_leaps_when_two_dice_match") {
        return;
    }
    // "If you roll the same number on two or more of the d8s, the orb leaps to a different target of your choice within 30 feet": eleven
    // d8 always have a pair; "a creature can be targeted only once by each casting".
    let tmp = Scratch::new("orb");
    let mut game = casting(&tmp, &["chromatic-orb"], 1, "humanoid");
    let g = &mut game;
    let mut most = 0;
    for _ in 0..6 {
        let before = lines(g, &["leaps to"]).len();
        g.world.hero.slots_spent = [0; 9];
        cast(g, "chromatic-orb Gob slot 9 mode Cold");
        let n = lines(g, &["leaps to"]).len() - before;
        assert!(n <= 2, "three foes, nobody twice: {}", log(g));
        most = most.max(n);
        next_turn(g);
    }
    assert_eq!(most, 2, "{}", log(g));
    // "The orb can't leap again unless you cast the spell with a level 2+ spell slot": from a level 1 slot once at the most.
    let tmp = Scratch::new("orb_once");
    let mut game = walkers(&tmp, &["chromatic-orb"]);
    let g = &mut game;
    let (mut none, mut one) = (0, 0);
    for _ in 0..25 {
        let before = lines(g, &["leaps to"]).len();
        g.world.hero.slots_spent = [0; 9];
        cast(g, "chromatic-orb Gob slot 1 mode Fire");
        match lines(g, &["leaps to"]).len() - before {
            0 => none += 1,
            1 => one += 1,
            n => panic!("{n} leaps: {}", log(g)),
        }
        next_turn(g);
        if none > 0 && one > 0 {
            break;
        }
    }
    assert!(none > 0 && one > 0, "{none} without, {one} with a leap");
}

#[test]
fn acid_goes_on_at_the_end_of_the_next_turn() {
    if !start("acid_goes_on_at_the_end_of_the_next_turn") {
        return;
    }
    // "4d4 Acid damage and 2d4 Acid damage at the end of its next turn"; "another 5d4 Acid damage at the end of its next turn".
    for (id, dice, score) in [("acid-arrow", "2d4", 1), ("vitriolic-sphere", "5d4", 1), ("vitriolic-sphere", "5d4", 30)] {
        let tmp = Scratch::new("acid");
        let mut game = casting(&tmp, &[id], score, "humanoid");
        let g = &mut game;
        let mut later = 0;
        for _ in 0..6 {
            g.world.hero.slots_spent = [0; 9];
            cast(g, &format!("{id} RatA"));
            later = lines(g, &["at the end of its next turn"]).len();
            assert!(lines(g, &["at the end of its next turn"]).iter().all(|l| l.contains(dice)), "{}", log(g));
            if later > 0 || score == 30 {
                break;
            }
            next_turn(g);
        }
        assert_eq!(later > 0, score == 1, "{id}: {}", log(g));
        let effects = npc_effects(g);
        next_turn(g);
        // (Once: nothing is left of it.)
        let l = log(g);
        let tail = l.rsplit(if id == "acid-arrow" { "Acid Arrow" } else { "Vitriolic Sphere" }).next().unwrap_or_default().to_string();
        assert_eq!(npc_effects(g).matches("ACI").count(), 0, "{effects} {tail}");
    }
    // "On a miss, the arrow splashes the target with acid for half as much of the initial damage only."
    let tmp = Scratch::new("splash");
    let mut game = room_with(&tmp, "wizard", 5, &["acid-arrow"], 900, |p| {
        held(p);
        stats(p, "giant-rat", |s| (s.ac, s.speed_ft) = (90, 1));
    });
    let g = &mut game;
    my_turn(g);
    cast(g, "acid-arrow RatA");
    let mut missed = !lines(g, &["splashed"]).is_empty();
    for _ in 0..5 {
        if missed {
            break;
        }
        next_turn(g);
        g.world.hero.slots_spent = [0; 9];
        cast(g, "acid-arrow RatA");
        missed = !lines(g, &["splashed"]).is_empty();
    }
    assert!(missed, "{}", log(g));
}

#[test]
fn an_arcane_hand_grasps_crushes_pushes_and_shields() {
    if !start("an_arcane_hand_grasps_crushes_pushes_and_shields") {
        return;
    }
    let tmp = Scratch::new("hand");
    let mut game = casting(&tmp, &["arcane-hand"], 1, "humanoid");
    let g = &mut game;
    let has = |g: &Game, x: &str| npc_effects(g).contains(x);
    // "the target has the Grappled condition ... While the hand grapples the target, you can take a Bonus Action to cause the hand to crush it".
    cast(g, "arcane-hand RatA mode Grasping_Hand");
    for _ in 0..8 {
        if has(g, "RatA:grappled") {
            break;
        }
        next_turn(g);
        assert_eq!(g.turn_command("cast arcane-hand RatA slot 0 mode Grasping_Hand"), "ok", "{}", log(g));
        frames(g, 30);
    }
    assert!(has(g, "RatA:grappled"), "{} {}", npc_effects(g), log(g));
    let crush = "cast arcane-hand RatA slot 0 mode Grasping_Hand:_crush";
    let (mut held, mut crushed) = (0, 0);
    for _ in 0..4 {
        next_turn(g);
        if has(g, "RatA:grappled") {
            held += 1;
            assert_eq!(g.turn_command(&crush.replace("RatA", "RatB")), "It doesn't hold that one");
            assert_eq!(g.turn_command(crush), "ok", "{}", log(g));
            frames(g, 30);
            crushed += 1;
            assert!(has(g, "RatA:grappled"), "crushing keeps the hold: {}", log(g));
        }
    }
    assert!(held > 0 && crushed > 0, "{}", log(g));
    // "Forceful Hand ... pushes the target up to 5 feet plus a number of feet equal to five times your spellcasting ability modifier";
    // it does one thing at a time: the grasp is over.
    for _ in 0..8 {
        next_turn(g);
        let from = at(g, "RatB");
        assert_eq!(g.turn_command("cast arcane-hand RatB slot 0 mode Forceful_Hand"), "ok", "{}", log(g));
        frames(g, 60);
        assert!(!has(g, "RatA:grappled"), "{}", npc_effects(g));
        if at(g, "RatB") != from {
            assert!(at(g, "RatB").0 > from.0 + 1, "{from:?} {:?}", at(g, "RatB"));
            break;
        }
    }
    // "Interposing Hand. The hand grants you Half Cover": +2 to the armor class against that foe.
    next_turn(g);
    assert_eq!(g.turn_command("cast arcane-hand Gob slot 0 mode Interposing_Hand"), "ok", "{}", log(g));
    frames(g, 20);
    assert!(g.world.hero.effects.iter().any(|e| matches!(e.buff, Some(Buff::Interposed { .. }))), "{}", log(g));
    let n = lines(g, &["Goblin Archer > ", "[half]"]).len();
    next_turn(g);
    assert!(lines(g, &["Goblin Archer > ", "[half]"]).len() > n, "{}", log(g));
}

#[test]
fn a_curse_is_the_one_that_was_chosen() {
    if !start("a_curse_is_the_one_that_was_chosen") {
        return;
    }
    let laid = |mode: &str, more: &[&str]| {
        let tmp = Scratch::new("curse");
        let spells: Vec<&str> = std::iter::once("bestow-curse").chain(more.iter().copied()).collect();
        let mut game = walkers(&tmp, &spells);
        let g = &mut game;
        for _ in 0..10 {
            g.world.hero.slots_spent = [0; 9];
            // (Slot 5: no concentration, and eight hours.)
            cast(g, &format!("bestow-curse Gob slot 5 mode {mode}"));
            if npc_effects(g).contains("Gob:") {
                return game;
            }
            next_turn(g);
        }
        panic!("{mode}: {}", log(g));
    };
    // "The target has Disadvantage on attack rolls against you."
    let mut game = laid("Attacks_against_you", &[]);
    let g = &mut game;
    let n = lines(g, &["Goblin Archer > ", "d20"]).len();
    next_turn(g);
    let after = lines(g, &["Goblin Archer > ", "d20"]);
    assert!(after.len() > n && after[n..].iter().all(|l| two_dice(l)), "{after:?}");
    // "In combat, the target must succeed on a Wisdom saving throw at the start of each of its turns or be forced to take the Dodge action."
    let mut game = laid("Faltering", &[]);
    let g = &mut game;
    for _ in 0..6 {
        next_turn(g);
    }
    assert!(!lines(g, &["Goblin Archer", "can only dodge"]).is_empty(), "{}", log(g));
    // "The target has Disadvantage on ability checks and saving throws made with that ability": Dexterity, against a Fireball.
    let mut game = laid("Dexterity", &["fireball"]);
    let g = &mut game;
    next_turn(g);
    cast(g, "fireball Gob slot 3");
    let save = lines(g, &["Goblin Archer", "DEX"]);
    assert!(save.iter().any(|l| l.contains('/')), "{save:?}");
}

#[test]
fn the_calmed_take_no_part_until_somebody_is_hurt() {
    if !start("the_calmed_take_no_part_until_somebody_is_hurt") {
        return;
    }
    let tmp = Scratch::new("calm");
    let mut game = walkers(&tmp, &["calm-emotions", "fire-bolt"]);
    let g = &mut game;
    for _ in 0..12 {
        g.world.hero.slots_spent = [0; 9];
        cast(g, "calm-emotions 7 5 mode Indifferent_to_its_foes");
        if npc_effects(g).matches("buff:calm-emotions").count() == 3 {
            break;
        }
        next_turn(g);
    }
    assert_eq!(npc_effects(g).matches("buff:calm-emotions").count(), 3, "{} {}", npc_effects(g), log(g));
    // "The creature becomes Indifferent about creatures of your choice that it's Hostile toward."
    let hits = |g: &mut Game| lines(g, &[" > ", "d20"]).len();
    let n = hits(g);
    for _ in 0..2 {
        next_turn(g);
    }
    assert_eq!(hits(g), n, "{}", log(g));
    // "This indifference ends if the target takes damage or witnesses its allies taking damage."
    for _ in 0..10 {
        g.turn_command("cast fire-bolt RatA");
        frames(g, 40);
        if npc_effects(g).matches("buff:calm-emotions").count() < 3 {
            break;
        }
        next_turn(g);
    }
    assert_eq!(npc_effects(g).matches("buff:calm-emotions").count(), 0, "{} {}", npc_effects(g), log(g));
    let n = hits(g);
    next_turn(g);
    assert!(hits(g) > n, "{}", log(g));
}

#[test]
fn a_breached_wall_of_ice_leaves_frigid_air() {
    if !start("a_breached_wall_of_ice_leaves_frigid_air") {
        return;
    }
    let tmp = Scratch::new("ice");
    let mut game = room_with(&tmp, "wizard", 20, &["wall-of-ice"], 900, |p| {
        held(p);
        // (Far from the wall, and weak ice: an unarmed wizard gets through.)
        for d in p.db.spells.iter_mut().filter(|d| d.id == "wall-of-ice") {
            for part in d.parts.iter_mut() {
                if let rustpg_engine::skills::SpellPart::Lasting { effect } = part {
                    assert_eq!((effect.section_hp, effect.section_ac), (30, 12));
                    effect.section_hp = 1;
                }
            }
        }
        stats(p, "goblin", |s| (s.speed_ft, s.abilities) = (0, Abilities([10; 6])));
        stats(p, "giant-rat", |s| (s.speed_ft, s.abilities, s.hp) = (30, Abilities([1; 6]), 900));
    });
    let g = &mut game;
    my_turn(g);
    cast(g, "wall-of-ice 3 5");
    let tiles = |g: &Game| field(g, "areas");
    let all = tiles(g);
    assert!(all.contains("wall-of-ice:"), "{all}");
    // "The wall is an object that can be damaged and thus breached": a blow at it.
    next_turn(g);
    let said: Vec<_> = [(3, 5), (2, 5), (4, 5)].into_iter().map(|t| (t, g.turn_command(&format!("attack {} {}", t.0, t.1)))).collect();
    let spot = said.iter().find(|s| s.1 == "ok").map(|s| s.0);
    assert!(spot.is_some(), "{said:?} {} {}", tiles(g), log(g));
    for _ in 0..8 {
        frames(g, 30);
        if !lines(g, &["a section is destroyed"]).is_empty() {
            break;
        }
        next_turn(g);
        let (x, y) = spot.unwrap();
        g.turn_command(&format!("attack {x} {y}"));
    }
    assert_eq!(lines(g, &["a section is destroyed"]).len(), 1, "{}", log(g));
    // "leaves behind a sheet of frigid air ... A creature moving through the sheet of frigid air for the first time on a turn makes a
    // Constitution saving throw": the rats on their way to the hero, and the hero who walks through.
    assert_eq!(tiles(g).matches("wall-of-ice:").count(), 2, "{}", tiles(g));
    let hero = |g: &mut Game| lines(g, &["Alex: CON"]).len();
    assert_eq!(hero(g), 0);
    next_turn(g);
    assert!(!lines(g, &["Rat: CON"]).is_empty(), "{}", log(g));
    let (x, y) = spot.unwrap();
    assert_eq!(g.turn_command(&format!("move {x} {}", y - 1)), "ok", "{}", log(g));
    frames(g, 200);
    assert_eq!(hero(g), 1, "{}", log(g));
}

#[test]
fn hellish_rebuke_answers_a_spell_too() {
    if !start("hellish_rebuke_answers_a_spell_too") {
        return;
    }
    // "in response to taking damage from a creature within 60 feet of yourself that you can see": a flame that asks for a save.
    let tmp = Scratch::new("rebuke");
    let mut game = room_with(&tmp, "warlock", 5, &["hellish-rebuke"], 900, |p| {
        alone(p);
        let a: StatAction = ron::from_str(r#"(name: "Flame", range_ft: 60, save: Dex, dc: 99, dice: "2d6", damage_type: Some(Fire), at_will: true)"#).unwrap();
        stats(p, "goblin", |s| (s.initiative, s.speed_ft, s.actions, s.attacks) = (Some(60), 0, vec![a.clone()], Vec::new()));
    });
    let g = &mut game;
    assert!(until(g, 4000, |g| field(g, "react") != "-"), "never asked: {}", log(g));
    assert!(field(g, "react").contains("hellish_rebuke"), "{}", field(g, "react"));
    // (The window's first row.)
    inject(&[], &[KeyCode::Enter]);
    frames(g, 2);
    inject(&[], &[]);
    frames(g, 60);
    assert!(!lines(g, &["Hellish Rebuke"]).is_empty() && saves(g, "DEX") >= 2, "{}", log(g));
}

#[test]
fn only_one_strikes_at_a_leaving_that_falls() {
    if !start("only_one_strikes_at_a_leaving_that_falls") {
        return;
    }
    let tmp = Scratch::new("leaving");
    let mut game = walkers(&tmp, &[]);
    let g = &mut game;
    // Two foes and more stand east of the hero.
    for _ in 0..4 {
        if ["Gob", "RatA", "RatB"].iter().filter(|w| at(g, w).0 == 4).count() >= 2 {
            break;
        }
        next_turn(g);
    }
    let beside: Vec<_> = ["Gob", "RatA", "RatB"].iter().map(|w| at(g, w)).filter(|t| t.0 == 4 && (t.1 - 6).abs() <= 1).collect();
    assert!(beside.len() >= 2, "{beside:?}");
    g.world.hero.hp = Some(1);
    let before = lines(g, &["opportunity attack"]).len();
    assert_eq!(g.turn_command("move 1 6"), "ok");
    frames(g, 60);
    // The first blow puts it down where it stood: it leaves nobody's reach any more.
    assert_eq!(lines(g, &["opportunity attack"]).len() - before, 1, "{}", log(g));
    assert!(log(g).contains("Alex falls unconscious"), "{}", log(g));
}
