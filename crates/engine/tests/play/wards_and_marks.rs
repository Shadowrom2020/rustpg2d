//! What stands between a spell and its target, and what one cast keeps (SRD 5.2.1; the spells and items are the starter library's
//! own): Sanctuary against a damaging spell, Hex laid on a new creature once the first is down, a readied spell paid for when it is
//! readied, the invisibility of a potion, and the damage of an orb's leap seen when it lands.

use rustpg_engine::runtime::Game;
use rustpg_engine::srd::conditions::{ActiveCondition, Buff};
use rustpg_engine::srd::{Abilities, Ability, StatSpell, StatSpellcasting};

use crate::common::{field, frames, until, Scratch};
use crate::curses_and_ways::lines;
use crate::enemies_and_slots::{cast, casting};
use crate::failed_saves::{log, on_gob, stats};
use crate::monster_tricks::held;
use crate::spell_pieces::{menu_rows, my_turn, next_turn, npc_effects, room_with, row_of};

fn start(name: &str) -> bool {
    crate::common::start(&format!("wards_and_marks::{name}"), 640, 360, 1.0 / 20.0)
}

/// How often a creature couldn't bring itself to act against one under Sanctuary.
fn held_back(g: &mut Game) -> usize {
    lines(g, &["can't bring itself to attack", "Sanctuary"]).len()
}

/// The last damage numbers that were shown.
fn numbers(g: &Game) -> String {
    let s = g.status();
    s.split("numbers=[").nth(1).and_then(|x| x.split(']').next()).unwrap_or_default().to_string()
}

fn foes_hp(p: &mut rustpg_engine::project::Project, hp: i32) {
    for id in ["goblin", "giant-rat"] {
        stats(p, id, |s| s.hp = hp);
    }
}

#[test]
fn sanctuary_asks_a_save_of_a_damaging_spell() {
    if !start("sanctuary_asks_a_save_of_a_damaging_spell") {
        return;
    }
    // "any creature who targets the warded creature with an attack roll or a damaging spell must succeed on a Wisdom saving throw or
    // either choose a new target or lose the attack or spell. This spell doesn't protect the warded creature from areas of effect."
    let spells = ["sanctuary", "fire-bolt", "magic-missile", "blight", "hold-person", "fireball"];
    let tmp = Scratch::new("ward");
    let mut game = room_with(&tmp, "sorcerer", 20, &spells, 900, |p| {
        held(p);
        foes_hp(p, 900);
    });
    let g = &mut game;
    // (The hero wards the goblin himself, DC 19; the wise pass that, the foolish never do.)
    let wisdom = |g: &mut Game, n: i32| {
        g.world.person.abilities = Abilities([16, 12, 30, 20, n, 20]);
        g.world.hero.slots_spent = [0; 9];
    };
    my_turn(g);
    // (Stunned: an attack of its own would end its ward.)
    g.console_command(r#"apply_condition("Gob", "stunned", 36000)"#);
    frames(g, 5);
    for (spell, asked) in [("fire-bolt", true), ("magic-missile", true), ("blight", true), ("hold-person", false), ("fireball", false)] {
        wisdom(g, 1);
        next_turn(g);
        cast(g, "sanctuary Gob");
        next_turn(g);
        assert!(on_gob(g).contains("sanctuary"), "{spell}: {} {}", npc_effects(g), log(g));
        let (n, hp) = (held_back(g), g.named_entity_hp("Gob").unwrap());
        wisdom(g, 1);
        cast(g, &format!("{spell} Gob"));
        assert_eq!(held_back(g) - n, usize::from(asked), "{spell}: once a spell, however many darts: {}", log(g));
        if asked {
            assert_eq!(g.named_entity_hp("Gob").unwrap(), hp, "{spell} is lost: {}", log(g));
        }
    }
    // One who makes the save casts it as ever.
    wisdom(g, 1);
    next_turn(g);
    cast(g, "sanctuary Gob");
    next_turn(g);
    wisdom(g, 60);
    let (n, hp) = (held_back(g), g.named_entity_hp("Gob").unwrap());
    cast(g, "magic-missile Gob");
    assert!(held_back(g) == n && g.named_entity_hp("Gob").unwrap() < hp, "{}", log(g));
}

#[test]
fn sanctuary_holds_a_monsters_spell_back() {
    if !start("sanctuary_holds_a_monsters_spell_back") {
        return;
    }
    let tmp = Scratch::new("ward_hero");
    let magic = StatSpellcasting { ability: Ability::Cha, dc: 15, attack: 90, spells: vec![StatSpell { spell: "magic-missile".into(), level: 1, innate: true, per_day: 9, ..Default::default() }], ..Default::default() };
    let mut game = room_with(&tmp, "fighter", 5, &[], 900, |p| {
        held(p);
        stats(p, "goblin", |s| (s.initiative, s.spellcasting) = (Some(-60), Some(magic.clone())));
    });
    let g = &mut game;
    my_turn(g);
    let ward: ActiveCondition = ron::from_str(r#"(buff: Some(Sanctuary(dc: 60)), source: "sanctuary@player", remaining: Some(600.0))"#).unwrap();
    g.world.hero.effects.push(ward);
    let hp = g.world.hero.hp;
    next_turn(g);
    assert!(!lines(g, &["Goblin Archer: Magic Missile"]).is_empty() && held_back(g) > 0, "{}", log(g));
    assert_eq!({ g.world.hero.hp }, hp, "{}", log(g));
}

#[test]
fn hex_is_laid_on_a_new_creature_once_the_first_is_down() {
    if !start("hex_is_laid_on_a_new_creature_once_the_first_is_down") {
        return;
    }
    // "If the target drops to 0 Hit Points before this spell ends, you can take a Bonus Action on a later turn to curse a new creature."
    let tmp = Scratch::new("hex_again");
    let mut game = room_with(&tmp, "warlock", 20, &["hex", "magic-missile"], 900, |p| {
        held(p);
        stats(p, "goblin", |s| s.hp = 900);
        stats(p, "giant-rat", |s| s.hp = 1);
    });
    let g = &mut game;
    my_turn(g);
    // (Two dead rats end no fight: the goblin stands.)
    cast(g, "hex RatA mode Dexterity");
    let spent = g.world.hero.slots_spent;
    let on = |g: &Game, who: &str| npc_effects(g).split('"').any(|x| x.starts_with(who) && x.contains("buff:hex"));
    // (Its row in the Cast window beside the one that spends a slot.)
    let offered = |g: &mut Game| {
        g.turn_command("action magic");
        let rows: Vec<String> = menu_rows(g).into_iter().filter(|r| r.contains("Hex")).collect();
        (rows.len() > 1).then(|| rows.last().unwrap().clone())
    };
    assert!(on(g, "RatA:"), "{}", npc_effects(g));
    let left = |g: &Game| g.world.hero.effects.iter().find(|a| matches!(a.buff, Some(Buff::HitDamage { .. }))).and_then(|a| a.remaining).unwrap_or(0.0);
    next_turn(g);
    // While the first stands there is nothing to move.
    assert_eq!(offered(g), None, "the first still stands");
    assert_ne!(g.turn_command("cast hex Gob slot 0"), "ok", "{}", log(g));
    cast(g, "magic-missile RatA");
    // Down on this turn: "on a later turn".
    assert_ne!(g.turn_command("cast hex Gob slot 0"), "ok", "{}", log(g));
    let slots = g.world.hero.slots_spent;
    next_turn(g);
    assert!(offered(g).is_some(), "{} {}", field(g, "concentration"), log(g));
    let before = left(g);
    // The same curse, the ability chosen when it was cast: nothing is asked again.
    let row = offered(g).unwrap();
    let k = row.split(':').next().unwrap();
    assert_eq!(g.turn_command(&format!("pick {k}")), "ok");
    assert!(!g.turn_command("menu").starts_with("mode["), "{}", g.turn_command("menu"));
    cast(g, "hex Gob slot 0");
    assert!(on_gob(g).contains("buff:hex"), "{} {}", npc_effects(g), log(g));
    let cursed: Vec<&'static str> = g.world.hero.effects.iter().filter_map(|a| a.buff.as_ref().map(|b| if matches!(b, Buff::HitDamage { .. }) { "damage" } else { "other" })).collect();
    assert_eq!(cursed.iter().filter(|x| **x == "damage").count(), 1, "one mark: {cursed:?}");
    assert!(lines(g, &["Hex [Dexterity]", "again"]).len() == 1, "{}", log(g));
    // No slot, no new hour, the Bonus Action.
    assert_eq!(g.world.hero.slots_spent, slots);
    assert!(slots != spent, "the darts took one");
    assert!(left(g) <= before, "{} of {before}", left(g));
    assert!(field(g, "concentration").starts_with("hex:"), "{}", field(g, "concentration"));
    assert_ne!(g.turn_command("cast hex RatB slot 0"), "ok", "{}", log(g));
    // Its damage now falls on the new one: a bare fist's 1 + 3, and 1d6.
    for _ in 0..12 {
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 20);
        if let Some(n) = lines(g, &["Alex > Goblin Archer", ": hit, "]).last().and_then(|l| l.rsplit(' ').next()?.parse::<i32>().ok()) {
            assert!((5..=10).contains(&n), "{}", log(g));
            return;
        }
        next_turn(g);
    }
    panic!("never hit: {}", log(g));
}

#[test]
fn a_readied_spell_is_paid_for_when_it_is_readied() {
    if !start("a_readied_spell_is_paid_for_when_it_is_readied") {
        return;
    }
    // "When you Ready a spell, you cast it as normal (expending any resources used to cast it) but hold its energy, which you release with
    // your Reaction when the trigger occurs. ... holding on to the spell's magic requires Concentration, which you can maintain up to the
    // start of your next turn."
    let tmp = Scratch::new("ready_pay");
    let mut game = casting(&tmp, &["chromatic-orb", "misty-step", "blight"], 10, "humanoid");
    let g = &mut game;
    let ready = |g: &mut Game, what: &str| {
        assert_eq!(g.turn_command("action ready"), "ok", "{}", log(g));
        let k = row_of(g, what);
        g.turn_command(&format!("pick {k}"))
    };
    let none = [0; 9];
    assert_eq!(g.world.hero.slots_spent, none);
    assert_eq!(ready(g, "Blight (slot 4)"), "ok");
    assert_eq!({ g.world.hero.slots_spent }, [0, 0, 0, 1, 0, 0, 0, 0, 0], "{}", log(g));
    assert!(field(g, "concentration").contains("blight"), "{}", field(g, "concentration"));
    // It is this turn's one spell with a slot.
    assert_ne!(g.turn_command("cast misty-step 3 9"), "ok", "{}", log(g));
    // Nobody comes: it is lost, slot and all.
    next_turn(g);
    assert_eq!({ g.world.hero.slots_spent }, [0, 0, 0, 1, 0, 0, 0, 0, 0], "{}", log(g));
    assert_eq!(field(g, "concentration"), "-");
    assert!(lines(g, &["(readied)"]).is_empty(), "{}", log(g));
    // And after another spell with a slot none can be readied.
    cast(g, "misty-step 3 9");
    assert_eq!(g.turn_command("action ready"), "ok", "{}", log(g));
    let rows = menu_rows(g);
    assert!(!rows.iter().any(|r| r.contains("slot") && !r.contains("One spell slot a turn")), "{rows:?}");
}

#[test]
fn a_potions_invisibility_ends_with_an_attack_or_a_spell() {
    if !start("a_potions_invisibility_ends_with_an_attack_or_a_spell") {
        return;
    }
    // "you have the Invisible condition for 1 hour. The effect ends early if you make an attack roll, deal damage, or cast a spell."
    let tmp = Scratch::new("unseen");
    let mut game = room_with(&tmp, "wizard", 20, &["fire-bolt", "misty-step"], 900, |p| {
        held(p);
        foes_hp(p, 900);
        // (The potion is the starter library's, not the example's.)
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/items.ron");
        let items: Vec<rustpg_engine::defs::ItemDef> = ron::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        p.db.items.extend(items.into_iter().filter(|d| d.id == "potion-of-invisibility"));
    });
    let g = &mut game;
    my_turn(g);
    g.console_command(r#"give_item("potion-of-invisibility", 3)"#);
    let unseen = |g: &Game| g.world.hero.effects.iter().find(|a| a.condition.is_some_and(|c| c.id() == "invisible")).and_then(|a| a.remaining);
    for act in ["cast misty-step 3 9", "attack Gob", "cast fire-bolt Gob"] {
        assert_eq!(g.turn_command("use potion-of-invisibility"), "ok", "{}", log(g));
        frames(g, 5);
        assert!(unseen(g).is_some_and(|s| s > 3500.0), "{:?} {}", unseen(g), log(g));
        next_turn(g);
        assert!(unseen(g).is_some(), "a turn of nothing keeps it");
        g.world.hero.slots_spent = [0; 9];
        g.turn_command("move 3 7");
        frames(g, 60);
        assert_eq!(g.turn_command(act), "ok", "{act}: {}", log(g));
        frames(g, 30);
        assert_eq!(unseen(g), None, "{act}: {}", log(g));
        next_turn(g);
    }
}

#[test]
fn a_leaps_damage_is_shown_when_the_orb_lands() {
    if !start("a_leaps_damage_is_shown_when_the_orb_lands") {
        return;
    }
    let tmp = Scratch::new("orb_number");
    let mut game = casting(&tmp, &["chromatic-orb"], 1, "humanoid");
    let g = &mut game;
    g.turn_command("fast off");
    for _ in 0..12 {
        g.world.hero.slots_spent = [0; 9];
        let n = lines(g, &["leaps to"]).len();
        assert_eq!(g.turn_command("cast chromatic-orb Gob slot 9 mode Cold"), "ok");
        let leaps = lines(g, &["leaps to"]).len() - n;
        if leaps > 0 {
            // Only the first orb's number is up while the leaps are still to come; then one orb after the other comes down, and with
            // each its number (or its *miss*).
            assert_ne!(field(g, "shown"), "-", "the leaps' numbers wait");
            let (mut last, mut air) = (numbers(g), g.shots_waiting().len());
            let (mut came, mut landed) = (Vec::new(), Vec::new());
            for k in 0..400 {
                frames(g, 1);
                let now = numbers(g);
                if now != last {
                    came.push(k);
                    last = now;
                }
                let left = g.shots_waiting().len();
                landed.extend(std::iter::repeat_n(k, air - left));
                air = left;
                if air == 0 && field(g, "shown") == "-" {
                    break;
                }
            }
            // (The first to land is the orb itself: its number was up already. A frame more or less between the two.)
            assert!(came.len() == leaps && came.iter().zip(&landed[1..]).all(|(a, b)| i32::abs(a - b) <= 1), "a number as each orb of {leaps} lands: numbers in frames {came:?}, orbs in {landed:?}");
            assert!(until(g, 60, |g| field(g, "shown") == "-"));
            return;
        }
        frames(g, 60);
        next_turn(g);
    }
    panic!("never leapt: {}", log(g));
}
