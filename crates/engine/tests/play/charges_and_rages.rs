//! The third batch of the SRD 5.2.1's wording: a charge (what a hit adds only after a straight run), what a rage forbids and
//! keeps away and how it is regained, Heat Metal's Constitution save, damage shared with a cloaker's victim, a hit point
//! maximum that an otyugh's poison takes, Flesh to Stone kept for its whole minute, the saves of Turn Undead and Abjure Foes in
//! the log, a second attack refused with its reason, and a lone hero dropped but stable. The monsters' attacks are the starter
//! library's own.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;

use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, gobs_attack, hero, log, on_gob, stats, two_dice};
use crate::follow_ups::{hits_like, library};
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_prep, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("charges_and_rages::{name}"), 640, 360, 1.0 / 20.0)
}

/// The rats (six and seven tiles from the hero) attack as `id` does and walk `speed` feet; the goblin hurts no one.
fn rats_like(id: &str, speed: u32) -> impl Fn(&mut Project) {
    let attacks = library(id).attacks;
    move |p: &mut Project| {
        stats(p, "goblin", |s| {
            s.speed_ft = 1;
            s.initiative = Some(-90);
            s.attacks.truncate(1);
            s.attacks[0].bonus = -90;
        });
        stats(p, "giant-rat", |s| {
            (s.speed_ft, s.initiative, s.attacks) = (speed, Some(60), attacks.clone());
            s.attacks.iter_mut().for_each(|a| a.bonus = 90);
        });
    }
}

fn kill(g: &mut Game, name: &str) {
    g.console_command(&format!(r#"heal_character("{name}", -4000)"#));
    frames(g, 4);
}

/// The hits of the rats on the hero in the log: the attack's name and the line.
fn rat_hits(g: &mut Game) -> Vec<String> {
    log(g).split(" | ").filter(|x| x.starts_with("Giant Rat > ")).map(str::to_string).collect()
}

#[test]
fn a_charge_counts_only_after_a_straight_run() {
    if !start("a_charge_counts_only_after_a_straight_run") {
        return;
    }
    for (id, dice) in [("boar", Some("Gore")), ("gorgon", Some("Gore")), ("allosaurus", Some("Claws")), ("goat", None)] {
        // From six tiles away: prone (the goat only hurts more). Allosaurus: a Bite with it.
        let tmp = Scratch::new("charge_run");
        let mut game = room_prep(&tmp, "fighter", 5, &[], 300, rats_like(id, 60), "", |g| kill(g, "RatA"));
        let g = &mut game;
        my_turn(g);
        let hits = rat_hits(g);
        println!("{id}: {hits:?}");
        // (The hero has stood up again: its own turn.)
        let falls = |g: &mut Game| log(g).matches("Alex: Prone").count();
        assert_eq!(falls(g), dice.is_some() as usize, "{id}: {}", log(g));
        if let Some(name) = dice {
            assert!(hits[0].contains(name), "{id} charges with it: {hits:?}");
        }
        assert_eq!(hits.len(), if id == "allosaurus" { 2 } else { 1 }, "{id}: {hits:?}");
        // Beside the hero already: no run, no fall.
        let before = falls(g);
        next_turn(g);
        assert!(falls(g) == before && rat_hits(g).len() > hits.len(), "{id}, from where it stands: {}", log(g));
        // Two tiles a turn: it arrives without a run.
        let tmp = Scratch::new("charge_slow");
        let mut game = room_prep(&tmp, "fighter", 5, &[], 300, rats_like(id, 10), "", |g| kill(g, "RatA"));
        let g = &mut game;
        for _ in 0..8 {
            my_turn(g);
            if !rat_hits(g).is_empty() {
                break;
            }
            next_turn(g);
        }
        assert!(!rat_hits(g).is_empty() && falls(g) == 0, "{id}, slowly: {}", log(g));
    }
}

/// A barbarian of `level` who is a wizard of level 5 too and has the Fire Bolt and Blur spells.
fn raging_wizard(g: &mut Game, subclass: &str) {
    g.world.hero.class.as_mut().unwrap().subclass = subclass.into();
    g.world.hero.more_classes.push(HeroClass { class: "wizard".into(), level: 5, ..Default::default() });
    frames(g, 2);
}

fn rages(g: &Game) -> bool {
    field(g, "class_fx").contains("player:rage")
}

#[test]
fn a_rage_allows_no_spell_no_concentration_and_no_fear() {
    if !start("a_rage_allows_no_spell_no_concentration_and_no_fear") {
        return;
    }
    let tmp = Scratch::new("rage_spells");
    let mut game = room_prep(&tmp, "barbarian", 11, &["fire-bolt", "blur"], 300, alone, "", |g| raging_wizard(g, "berserker"));
    let g = &mut game;
    my_turn(g);
    // Not raging: frightened as anyone, and concentrating.
    g.console_command(r#"apply_condition("player", "frightened", 600)"#);
    assert_eq!(g.turn_command("cast blur"), "ok");
    frames(g, 4);
    assert!(hero(g).contains(&"frightened") && field(g, "concentration").contains("blur"), "{:?} {}", hero(g), field(g, "concentration"));
    next_turn(g);
    assert_eq!(g.turn_command("class rage"), "ok");
    frames(g, 4);
    assert!(rages(g) && !hero(g).contains(&"frightened") && !field(g, "concentration").contains("blur"), "{:?} {} {}", hero(g), field(g, "concentration"), log(g));
    assert_eq!(g.turn_command("cast fire-bolt Gob"), "No spells while raging");
    assert_eq!(g.turn_command("action magic"), "No spells while raging");
    // The immunity lasts as long as the rage.
    for id in ["frightened", "charmed"] {
        g.console_command(&format!(r#"apply_condition("player", "{id}", 600)"#));
        frames(g, 2);
        assert!(!hero(g).contains(&id), "{id} while raging: {:?}", hero(g));
    }
    g.console_command(r#"apply_condition("player", "incapacitated", 6)"#);
    frames(g, 4);
    assert!(!rages(g), "{}", field(g, "class_fx"));
    next_turn(g);
    next_turn(g);
    g.console_command(r#"apply_condition("player", "frightened", 600)"#);
    frames(g, 2);
    assert!(hero(g).contains(&"frightened"), "after the rage: {:?}", hero(g));
    assert_eq!(g.turn_command("cast fire-bolt Gob"), "ok");
}

#[test]
fn a_persistent_rage_comes_back_at_initiative_once_a_long_rest() {
    if !start("a_persistent_rage_comes_back_at_initiative_once_a_long_rest") {
        return;
    }
    // (The level, the uses spent, whether they came back since the last long rest already.)
    for (level, spent, had, back) in [(15, 4, false, true), (15, 1, false, false), (14, 4, false, false), (15, 4, true, false)] {
        let tmp = Scratch::new("rage_back");
        // (In the save the room starts from: the foes in sight begin the fight as the game does.)
        let was = if had { r#", "persistent-rage": 1"# } else { "" };
        let save = format!(r#", hero: (class: Some((class: "barbarian")), level: {level}, spent: {{"rage": {spent}{was}}})"#);
        let mut game = room_prep(&tmp, "barbarian", level, &[], 1, alone, &save, |_| {});
        let g = &mut game;
        let used = |g: &Game| g.world.hero.spent.get("rage").copied().unwrap_or(0);
        assert_eq!(used(g), if back { 0 } else { spent }, "level {level}, {spent} spent: {}", log(g));
        assert_eq!(log(g).contains("Rage 5/5"), back, "{}", log(g));
        if !back {
            continue;
        }
        // Ten rounds of doing nothing: it lasts.
        my_turn(g);
        assert_eq!(g.turn_command("class rage"), "ok");
        for _ in 0..4 {
            next_turn(g);
        }
        assert!(rages(g), "{}", log(g));
        // Not again until a long rest is over.
        assert!(g.world.hero.spent.contains_key("persistent-rage"));
        for who in ["Gob", "RatA", "RatB"] {
            kill(g, who);
        }
        assert!(until(g, 2000, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
        g.console_command("long_rest()");
        frames(g, 200);
        assert!(!g.world.hero.spent.contains_key("persistent-rage") && used(g) == 0, "{:?}", g.world.hero.spent.iter().collect::<Vec<_>>());
    }
}

#[test]
fn heat_metal_asks_for_a_save_and_a_burnt_hand_lets_go() {
    if !start("heat_metal_asks_for_a_save_and_a_burnt_hand_lets_go") {
        return;
    }
    // (CON, chain mail in its Gear): fails and drops; fails in armor it can't drop; saves.
    for (con, armor) in [(1, false), (1, true), (60, false)] {
        let tmp = Scratch::new("heat");
        let mut game = room_with(&tmp, "druid", 5, &["heat-metal"], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                s.abilities.0[2] = con;
                s.gear = if armor { vec!["Chain Mail".into()] } else { vec![] };
            });
        });
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command("cast heat-metal Gob"), "ok");
        frames(g, 6);
        let l = log(g);
        println!("CON {con} armor {armor}: {l}");
        assert!(l.contains("Goblin Archer: CON"), "{l}");
        let dropped = con == 1 && !armor;
        assert_eq!(l.contains("Goblin Archer drops the "), dropped, "{l}");
        assert_eq!(on_gob(g).contains("buff:heat-metal"), con == 1 && armor, "{} {l}", npc_effects(g));
        next_turn(g);
        let hit = gobs_attack(g);
        if armor {
            assert!(two_dice(&hit), "disadvantage: {hit} {}", log(g));
        } else if !dropped {
            assert!(!two_dice(&hit) && hit.contains("Scimitar"), "{hit}");
        }
        // The Bonus Action burns it again while it holds the metal.
        let again = g.turn_command("cast heat-metal Gob slot 0");
        println!("again: {again}; {hit}");
        frames(g, 6);
        assert_eq!(again, if dropped { "It dropped the metal" } else { "ok" }, "{}", log(g));
        assert_eq!(log(g).matches("Goblin Archer: CON").count(), 2 - dropped as usize, "{}", log(g));
        if dropped {
            assert!(hit.contains("Unarmed strike"), "it fights without it: {hit}");
        }
    }
}

#[test]
fn a_cloaker_halves_its_damage_and_its_victim_takes_as_much() {
    if !start("a_cloaker_halves_its_damage_and_its_victim_takes_as_much") {
        return;
    }
    let tmp = Scratch::new("share");
    let mut game = room_with(&tmp, "wizard", 5, &["magic-missile", "burning-hands"], 300, |p| {
        hits_like("cloaker", "Attach")(p);
        stats(p, "goblin", |s| (s.attacks[0].dice, s.attacks[0].extra) = ("1".into(), Vec::new()));
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["blinded"], "{}", log(g));
    let (mine, gob) = (g.world.hero.hp.unwrap(), foe_hp(g));
    // Magic Missile is for "a creature of your choice that you can see": not for one with a cloaker over their head.
    assert_eq!(g.turn_command("cast magic-missile Gob"), "You can't see them");
    // (Blinded, a sword would miss often: Burning Hands always hurts, and asks for no sight.)
    assert_eq!(g.turn_command("cast burning-hands Gob"), "ok");
    frames(g, 6);
    let (taken, shared) = (gob - foe_hp(g), mine - g.world.hero.hp.unwrap());
    println!("taken {taken}, shared {shared}: {}", log(g));
    assert!(taken > 0 && taken == shared, "it takes {taken}, the hero {shared}: {}", log(g));
    // The log says what each took, not what was rolled: the fire's half, then the hero's part of it.
    let said = |g: &mut Game, who: &str| log(g).split(" | ").filter_map(|l| l.strip_prefix(who)?.strip_prefix(": ")?.rsplit(", ").next()?.parse::<i32>().ok()).sum::<i32>();
    assert_eq!((said(g, "Goblin Archer"), said(g, "Alex")), (taken, shared), "{}", log(g));
}

/// The goblin's hit points.
fn foe_hp(g: &Game) -> i32 {
    let s = g.status();
    let fight = s.split(" combat=").nth(1).unwrap_or_default();
    fight.split("Gob:").nth(1).and_then(|x| x.split('/').next()).and_then(|x| x.parse().ok()).unwrap_or(0)
}

#[test]
fn a_poison_takes_hit_points_off_the_maximum_at_each_long_rest() {
    if !start("a_poison_takes_hit_points_off_the_maximum_at_each_long_rest") {
        return;
    }
    for (id, name) in [("otyugh", "Bite"), ("death-dog", "Bite")] {
        let tmp = Scratch::new("max_rest");
        let mut game = room_with(&tmp, "fighter", 5, &[], 1, |p| {
            hits_like(id, name)(p);
            stats(p, "goblin", |s| (s.hp, s.attacks[0].dice) = (1, "1".into()));
        });
        let g = &mut game;
        // (A death dog's bite asks for a save.)
        g.world.person.abilities.0[2] = -90;
        my_turn(g);
        assert!(hero(g).contains(&"poisoned"), "{id}: {:?} {}", hero(g), log(g));
        for who in ["Gob", "RatA", "RatB"] {
            kill(g, who);
        }
        assert!(until(g, 2000, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
        g.world.person.abilities.0[2] = 1;
        frames(g, 2);
        let full = max_hp(g);
        let mut last = full;
        for night in 1..=2 {
            g.world.person.last_long_rest = None;
            g.console_command("long_rest()");
            frames(g, 200);
            let rested = g.world.hero.hp;
            let now = max_hp(g);
            println!("{id} night {night}: {last} -> {now}");
            assert!((1..=10).contains(&(last - now)) && rested == Some(now), "{id} night {night}: {last} -> {now}, {rested:?}");
            last = now;
        }
        // It is cured: the maximum is what it was.
        (g.world.person.abilities.0[2], g.world.person.last_long_rest) = (90, None);
        g.console_command("long_rest()");
        frames(g, 200);
        assert!(!hero(g).contains(&"poisoned"), "{id}: {:?}", hero(g));
        g.world.person.abilities.0[2] = 1;
        frames(g, 2);
        assert_eq!(max_hp(g), full, "{id}");
    }
}

/// The hero's hit point maximum: what healing fills up to.
fn max_hp(g: &mut Game) -> i32 {
    g.console_command("heal(5000)");
    frames(g, 2);
    g.world.hero.hp.unwrap()
}

#[test]
fn flesh_to_stone_kept_for_its_minute_stays() {
    if !start("flesh_to_stone_kept_for_its_minute_stays") {
        return;
    }
    // Kept for the ten rounds, or given up after five.
    for kept in [true, false] {
        let tmp = Scratch::new("stone_kept");
        let mut game = room_with(&tmp, "wizard", 13, &["flesh-to-stone"], 300, alone);
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command("cast flesh-to-stone Gob"), "ok");
        frames(g, 6);
        for _ in 0..5 {
            next_turn(g);
        }
        assert!(on_gob(g).contains("petrified"), "{} {}", npc_effects(g), log(g));
        if !kept {
            g.console_command(r#"apply_condition("player", "incapacitated", 6)"#);
            frames(g, 4);
        }
        for _ in 0..7 {
            next_turn(g);
        }
        assert!(!field(g, "concentration").contains("flesh"), "{}", field(g, "concentration"));
        assert_eq!(on_gob(g).contains("petrified"), kept, "{} {}", npc_effects(g), log(g));
    }
}

#[test]
fn turned_and_abjured_foes_say_their_saves() {
    if !start("turned_and_abjured_foes_say_their_saves") {
        return;
    }
    for (class, act) in [("cleric", "turn-undead"), ("paladin", "abjure-foes")] {
        let tmp = Scratch::new("said");
        let mut game = room_with(&tmp, class, 9, &[], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| s.creature_type = "undead".into());
        });
        let g = &mut game;
        my_turn(g);
        let done = [format!("class {act} Gob"), format!("class {act}")].iter().map(|c| g.turn_command(c)).find(|r| r == "ok");
        assert!(done.is_some(), "{class}: {}", field(g, "class_acts"));
        frames(g, 4);
        let l = log(g);
        println!("{act}: {l}");
        assert!(l.contains("Goblin Archer: WIS ") && l.contains("Frightened"), "{act}: {l}");
    }
}

#[test]
fn a_second_attack_is_refused_with_its_reason() {
    if !start("a_second_attack_is_refused_with_its_reason") {
        return;
    }
    let tmp = Scratch::new("refused");
    let mut game = room_with(&tmp, "wizard", 5, &["fire-bolt"], 300, alone);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("attack Gob"), "ok");
    frames(g, 6);
    assert_eq!(g.turn_command("attack Gob"), "Action used");
}

#[test]
fn a_lone_hero_dropped_but_stable_is_defeated() {
    if !start("a_lone_hero_dropped_but_stable_is_defeated") {
        return;
    }
    // By a venom that leaves its victim stable, and by three made death saves: the same end.
    for venom in [true, false] {
        let tmp = Scratch::new("stable");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            hits_like("phase-spider", "Bite")(p);
            if !venom {
                stats(p, "goblin", |s| s.attacks[0].on_hit.clear());
            }
        });
        let g = &mut game;
        my_turn(g);
        g.world.hero.hp = Some(1);
        if !venom {
            g.world.hero.effects.clear();
        }
        assert_eq!(g.turn_command("end"), "ok");
        assert!(until(g, 6000, |g| field(g, "menu") == "defeated"), "venom {venom}: {}", g.status());
        assert_eq!((field(g, "combat"), g.world.hero.hp), ("off".into(), Some(0)), "venom {venom}");
    }
}
