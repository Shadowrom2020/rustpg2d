//! What one turn of a monster holds (SRD 5.2.1, *Multiattack*: "This entry details the attacks a creature can make, as well as any
//! additional abilities it can use, as part of the Attack action"; `StatBlock::multiattack_of`): the attacks, save actions and
//! spells it names, each so many times, and anything else instead of all of them. The blocks are the starter library's own.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::SpellDef;
use rustpg_engine::srd::statblock::spend_multi;
use rustpg_engine::srd::{Abilities, MultiUse, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, hero, log, stats};
use crate::follow_ups::library;
use crate::spell_pieces::{my_turn, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("multiattack::{name}"), 640, 360, 1.0 / 20.0)
}

/// The starter library's spells in place of the example's.
pub(crate) fn library_spells(p: &mut Project) {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/spells.ron");
    p.db.spells = ron::from_str::<Vec<SpellDef>>(&std::fs::read_to_string(file).unwrap()).unwrap();
}

/// The goblin has the whole stat block of `id`, hits always and hardly hurts.
pub(crate) fn as_whole(id: &str) -> impl Fn(&mut Project) {
    let from = library(id);
    move |p: &mut Project| {
        library_spells(p);
        alone(p);
        stats(p, "goblin", |s| {
            *s = StatBlock { initiative: Some(60), hp: 9999, legendary: Vec::new(), legendary_points: 0, ..from.clone() };
            // (The hero stays outside, to be hit: `swallowing.rs` has the rest.)
            s.actions.retain(|a| a.swallow.is_none());
            for a in &mut s.attacks {
                (a.dice, a.bonus) = ("1".into(), 90);
                a.extra.clear();
            }
            for a in &mut s.actions {
                if !a.dice.is_empty() {
                    a.dice = "1".into();
                }
                a.extra.clear();
            }
        });
    }
}

/// The names of what the goblin did in `lines`, in order: attacks, and save actions with a `!`.
pub(crate) fn uses(b: &StatBlock, lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines {
        if let Some(rest) = l.strip_prefix("Goblin Archer > ") {
            out.extend(b.attacks.iter().filter(|a| rest.contains(&format!("{}:", a.name)) || rest.contains(&format!("({})", a.name)) || rest.contains(&a.name)).map(|a| a.name.clone()).next());
        } else if let Some(rest) = l.strip_prefix("Goblin Archer: ") {
            out.extend(b.actions.iter().filter(|a| !a.bonus && rest == a.name).map(|a| format!("!{}", a.name)).next());
        }
    }
    out
}

/// Plays the goblin's next turn; the lines it added to the log.
pub(crate) fn its_turn(g: &mut Game) -> Vec<String> {
    let lines = |g: &mut Game| log(g).split(" | ").map(str::to_string).collect::<Vec<_>>();
    let before = lines(g);
    assert_eq!(g.turn_command("end"), "ok");
    frames(g, 2);
    my_turn(g);
    // (The log keeps its last 40 lines: the new ones follow the longest end of the old ones it begins with.)
    let now = lines(g);
    let kept = (0..=before.len().min(now.len())).rev().find(|n| before[before.len() - n..] == now[..*n]).unwrap_or(0);
    now[kept..].to_vec()
}

#[test]
fn a_turn_holds_what_the_multiattack_names() {
    if !start("a_turn_holds_what_the_multiattack_names") {
        return;
    }
    // (Monster; what one turn of it has to show at least once in six.)
    let cases: [(&str, &[&str]); 12] = [
        ("vampire", &["Grave Strike", "!Bite"]),
        ("behir", &["Bite", "!Constrict"]),
        ("chimera", &["Ram", "Bite", "Claw"]),
        ("gladiator", &["Spear"]),
        ("marilith", &["Pact Blade", "!Constrict"]),
        ("mummy", &["Rotting Fist", "!Dreadful Glare"]),
        ("salamander", &["Flame Spear", "!Constrict"]),
        ("tarrasque", &["Bite", "Tail"]),
        ("young-brass-dragon", &["Rend", "!Sleep Breath"]),
        ("barbed-devil", &["Claws", "Tail"]),
        ("otyugh", &["Bite", "Tentacle", "!Tentacle Slam"]),
        // (Its Claw, which its Multiattack doesn't name, paralyzes: worth its whole action.)
        ("ghoul", &["Claw"]),
    ];
    for (id, shows) in cases {
        let b = library(id);
        let tmp = Scratch::new("multi_turn");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, as_whole(id));
        let g = &mut game;
        my_turn(g);
        let mut seen: Vec<String> = Vec::new();
        for turn in 0..6 {
            g.world.hero.hp = Some(1000);
            // (The first was played before the hero's.)
            let lines = if turn == 0 { log(g).split(" | ").map(str::to_string).collect() } else { its_turn(g) };
            // (More than one turn of it when the hero could do nothing in between.)
            for lines in lines.split(|l| l.starts_with("Round ")) {
                let did = uses(&b, lines);
                println!("{id} {turn}: {did:?}");
                // Everything of the turn is part of one way of the Multiattack, or one thing alone took the whole action.
                let mut left = b.multiattack_of.clone();
                let fits = did.iter().all(|u| spend_multi(&mut left, if let Some(a) = u.strip_prefix('!') { MultiUse::Action(a) } else { MultiUse::Attack(u) }));
                assert!(fits || did.len() == 1, "{id}: {did:?} {lines:?}");
                seen.extend(did);
            }
        }
        for s in shows {
            assert!(seen.iter().any(|x| x == s), "{id} never used {s}: {seen:?} {}", log(g));
        }
    }
}

#[test]
fn an_action_the_multiattack_does_not_name_takes_the_whole_of_it() {
    if !start("an_action_the_multiattack_does_not_name_takes_the_whole_of_it") {
        return;
    }
    // The otyugh's Tentacle Slam on one it holds: no attack before or after it in the turn.
    let tmp = Scratch::new("multi_whole");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, as_whole("otyugh"));
    let g = &mut game;
    let b = library("otyugh");
    my_turn(g);
    assert!(hero(g).contains(&"grappled"), "{:?} {}", hero(g), log(g));
    let did = uses(&b, &its_turn(g));
    assert_eq!(did, ["!Tentacle Slam"], "{}", log(g));
}

#[test]
fn a_dragon_with_a_spell_in_an_attacks_place_still_comes_near() {
    if !start("a_dragon_with_a_spell_in_an_attacks_place_still_comes_near") {
        return;
    }
    let tmp = Scratch::new("multi_dragon");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        as_whole("adult-red-dragon")(p);
        // (Its breath and its one Fireball kept out of it.)
        stats(p, "goblin", |s| {
            s.actions.clear();
            s.spellcasting.as_mut().unwrap().spells.retain(|x| x.spell == "scorching-ray");
            s.attacks = library("adult-red-dragon").attacks;
        });
    });
    let g = &mut game;
    my_turn(g);
    for _ in 0..3 {
        g.world.hero.hp = Some(1000);
        let lines = its_turn(g);
        let rays = lines.iter().filter(|l| l.starts_with("Goblin Archer: Scorching Ray")).count();
        let rends = lines.iter().filter(|l| l.starts_with("Goblin Archer > Alex (Rend)")).count();
        assert!(rays <= 1 && rays + rends == 3, "three Rends, or two and the spell in the third's place: {lines:?}");
    }
}

#[test]
fn a_vampires_charm_makes_its_target_willing() {
    if !start("a_vampires_charm_makes_its_target_willing") {
        return;
    }
    for id in ["vampire", "vampire-bat"] {
        let from = library(id);
        let tmp = Scratch::new("vampire_charm");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            as_whole(id)(p);
            stats(p, "goblin", |s| {
                s.actions = from.actions.clone();
                s.actions.iter_mut().for_each(|a| a.dc = 99);
                s.hp = 300;
                // (Its strikes land on nobody: they would end the charm.)
                s.attacks.iter_mut().for_each(|a| a.bonus = -90);
            });
        });
        let g = &mut game;
        my_turn(g);
        let l = log(g);
        // Charm (its Bonus Action), then the Bite in the same turn, whose damage doesn't end the charm.
        let (charm, bite) = (l.find("Goblin Archer: Charm"), l.find("Goblin Archer: Bite"));
        assert!(charm.is_some() && charm < bite && hero(g).contains(&"charmed"), "{id}: {:?} {l}", hero(g));
        let c = g.world.hero.effects.iter().find(|a| a.source.starts_with("charm-person@")).unwrap();
        assert!(c.remaining.is_some_and(|r| r > 86_000.0 && r <= 86_400.0), "24 hours: {c:?}");
        // The next turn too: still charmed, no second Charm.
        its_turn(g);
        let l = log(g);
        assert!(l.matches("Goblin Archer: Bite").count() == 2 && l.matches("Goblin Archer: Charm").count() == 1 && hero(g).contains(&"charmed"), "{id}: {l}");
        // Damage from its side ends it, somebody else's doesn't.
        g.console_command("hurt 5");
        frames(g, 3);
        assert!(hero(g).contains(&"charmed"), "{id}: nobody's damage: {}", log(g));
    }
}

#[test]
fn a_strike_of_the_charmers_ends_the_charm() {
    if !start("a_strike_of_the_charmers_ends_the_charm") {
        return;
    }
    let tmp = Scratch::new("vampire_strikes");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        as_whole("vampire")(p);
        stats(p, "goblin", |s| s.actions.iter_mut().for_each(|a| a.dc = 99));
    });
    let g = &mut game;
    my_turn(g);
    let l = log(g);
    let (bite, strike) = (l.find("Goblin Archer: Bite"), l.find("Goblin Archer > "));
    assert!(bite.is_some() && bite < strike && l.contains("Charm Person ends") && !hero(g).contains(&"charmed"), "{:?} {l}", hero(g));
}

#[test]
fn a_bat_without_an_attack_flies_to_whom_it_can_bite() {
    if !start("a_bat_without_an_attack_flies_to_whom_it_can_bite") {
        return;
    }
    // From across the room, held by something else: it comes and bites; nobody to bite and its Charm spent: it stays and dodges.
    let bat = library("vampire-bat");
    for held in [true, false] {
        let tmp = Scratch::new("bat");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            library_spells(p);
            alone(p);
            stats(p, "goblin", |s| (s.speed_ft, s.initiative, s.attacks[0].bonus) = (1, Some(-90), -90));
            stats(p, "giant-rat", |s| {
                *s = StatBlock { hp: 200, initiative: Some(-10), actions: bat.actions.iter().filter(|a| a.name == "Bite").cloned().collect(), ..bat.clone() };
                s.actions.iter_mut().for_each(|a| a.dc = 99);
            });
        });
        let g = &mut game;
        my_turn(g);
        if held {
            g.console_command(r#"apply_condition("player", "restrained", 600)"#);
            frames(g, 2);
        }
        for _ in 0..4 {
            its_turn(g);
        }
        assert_eq!(log(g).contains("Giant Rat: Bite"), held, "{}", log(g));
    }
}

/// The goblin casts `parts` as a spell (a cantrip of an action, 60 ft) at whom it likes.
fn casts(parts: &str) -> impl Fn(&mut Project) {
    let mut d: SpellDef = SpellDef::fresh("test-spell");
    (d.name, d.level) = ("Test Spell".into(), 0);
    d.range = rustpg_engine::skills::SpellRange::Feet(60);
    d.parts = ron::from_str(parts).unwrap();
    move |p: &mut Project| {
        alone(p);
        p.db.spells.push(d.clone());
        stats(p, "goblin", |s| {
            (s.initiative, s.spellcasting) = (Some(60), Some(ron::from_str(r#"(level: 1, dc: 99, attack: 90, spells: [(spell: "test-spell", level: 0, innate: true)])"#).unwrap()));
        });
    }
}

const TWO: &str = r#"[Save(ability: Dex, half: true), Damage(by_level: [(0, "7")], damage_type: Some(Fire)), Damage(by_level: [(0, "7")], damage_type: Some(Radiant))]"#;

#[test]
fn a_spell_of_two_damage_types_is_one_hit() {
    if !start("a_spell_of_two_damage_types_is_one_hit") {
        return;
    }
    // The sum on one line; a resistance halves its own type alone; half on a success is half of the sum.
    for (what, dc, took) in [("whole", 99, 14), ("resists fire", 99, 10), ("saved", -99, 7)] {
        let tmp = Scratch::new("two_types");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            casts(TWO)(p);
            stats(p, "goblin", |s| s.spellcasting.as_mut().unwrap().dc = dc);
        });
        let g = &mut game;
        my_turn(g);
        if what == "resists fire" {
            g.world.person.own.resistances = vec!["fire".into()];
        }
        let hp = g.world.hero.hp.unwrap();
        let lines = its_turn(g);
        assert_eq!(hp - g.world.hero.hp.unwrap(), took, "{what}: {lines:?}");
        let said: Vec<&String> = lines.iter().filter(|l| l.starts_with("Alex: DEX")).collect();
        assert!(said.len() == 1 && said[0].ends_with(&format!(", {took}")), "{what}: {lines:?}");
    }
    // Concentrating: one save, against the sum (DC 10: 14 / 2 is less).
    let tmp = Scratch::new("two_types_conc");
    let mut game = room_with(&tmp, "wizard", 5, &["blur"], 300, casts(TWO));
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast blur"), "ok");
    frames(g, 4);
    let rolls = |g: &Game| g.world.dice.rolls.iter().filter(|r| r.id == "save:con").count();
    let before = rolls(g);
    its_turn(g);
    assert_eq!(rolls(g) - before, 1, "{:?}", g.world.dice.rolls);
}

#[test]
fn a_dominated_target_saves_again_when_hurt() {
    if !start("a_dominated_target_saves_again_when_hurt") {
        return;
    }
    let tmp = Scratch::new("dominated");
    let mut game = room_with(&tmp, "wizard", 11, &["dominate-person", "charm-person", "magic-missile"], 300, |p| {
        library_spells(p);
        alone(p);
        stats(p, "goblin", |s| {
            (s.creature_type, s.abilities) = ("humanoid".into(), Abilities([10, 10, 10, 10, 6, 10]));
            s.attacks[0].bonus = -90;
        });
    });
    let g = &mut game;
    my_turn(g);
    let on = |g: &Game| crate::spell_pieces::npc_effects(g).contains("Gob:charmed");
    for spell in ["dominate-person", "charm-person"] {
        assert!((0..6).any(|_| {
            g.world.hero.slots_spent = [0; 9];
            assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok");
            frames(g, 4);
            let done = on(g);
            if !done {
                its_turn(g);
            }
            done
        }), "{spell}: {}", log(g));
        its_turn(g);
        assert!(on(g), "{spell}: no save at its turns: {}", log(g));
        // Hurt: a save each time, and it goes on after a failure; the charm of Charm Person is over at once.
        let saves = |g: &mut Game| log(g).matches("Goblin Archer: Dominate Person holds").count();
        let before = saves(g);
        g.world.hero.slots_spent = [0; 9];
        assert_eq!(g.turn_command("cast magic-missile Gob"), "ok");
        frames(g, 6);
        if spell == "dominate-person" {
            assert!(saves(g) > before && on(g) || log(g).contains("Goblin Archer: Dominate Person ends"), "{}", log(g));
            assert!((0..80).any(|_| {
                if on(g) {
                    crate::bites::hurt_gob(g, 1);
                }
                !on(g)
            }), "never saved: {}", log(g));
        } else {
            assert!(!on(g) && log(g).contains("Goblin Archer: Charm Person ends"), "{}", log(g));
        }
        its_turn(g);
    }
}

#[test]
fn superior_hunters_defense_resists_a_type_until_the_turn_ends() {
    if !start("superior_hunters_defense_resists_a_type_until_the_turn_ends") {
        return;
    }
    let strikes = |p: &mut Project| {
        alone(p);
        // (The example's fighter gets the ranger's feature.)
        let f = ron::from_str(r#"(id: "superior", name: "Superior Hunter's Defense", level: 1, text: "", effects: [ReactionResistDamage])"#).unwrap();
        let fighter = p.db.classes.iter_mut().find(|c| c.id == "fighter").unwrap();
        fighter.features.push(f);
        fighter.levels[0].features.push("superior".into());
        stats(p, "goblin", |s| {
            (s.initiative, s.multiattack) = (Some(60), 2);
            s.attacks.truncate(1);
            let a = &mut s.attacks[0];
            (a.bonus, a.dice) = (90, "20".into());
            a.damage_type = Some(rustpg_engine::srd::DamageType::Slashing);
            a.extra = vec![ron::from_str(r#"(dice: "10", damage_type: Some(Fire))"#).unwrap()];
        });
    };
    let tmp = Scratch::new("hunter_defends");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, strikes);
    let g = &mut game;
    // Taken at the first blow: half of the slashing of both, the fire whole; refused: all of it.
    for (row, took) in [("Superior Hunter's Defense", 40), ("No reaction", 60)] {
        assert!(until(g, 2000, |g| field(g, "react") != "-"), "{} {}", field(g, "combat"), log(g));
        assert_eq!(field(g, "react"), "hunters_defense|pass");
        let before = g.world.hero.hp.unwrap();
        crate::fight_menu::row(g, row);
        // (Refused at the first blow, it is offered at the second.)
        while field(g, "combat").split(':').nth(1) != Some("player") || field(g, "react") != "-" {
            if field(g, "react") != "-" {
                crate::fight_menu::row(g, "No reaction");
            }
            frames(g, 1);
        }
        assert_eq!(before - g.world.hero.hp.unwrap(), took, "{row}: {}", log(g));
        // (Over with the goblin's turn.)
        assert!(!g.world.hero.effects.iter().any(|a| a.source.contains("Superior")), "{:?}", g.world.hero.effects);
        assert_eq!(g.turn_command("end"), "ok");
    }
    // Damage that is no attack's (a spell's save): by rule.
    let tmp = Scratch::new("hunter_spell");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        strikes(p);
        casts(&TWO.replace('7', "20"))(p);
    });
    let g = &mut game;
    let before = g.world.hero.hp.unwrap();
    my_turn(g);
    assert!(before - g.world.hero.hp.unwrap() == 30 && log(g).contains("Superior Hunter's Defense, Resistance"), "{}", log(g));
}

#[test]
fn a_poisoned_arrow_is_one_hit() {
    if !start("a_poisoned_arrow_is_one_hit") {
        return;
    }
    // More damage of a hit without a save is the hit's own: on its line, and halved with it.
    let tmp = Scratch::new("poisoned_hit");
    let mut game = room_with(&tmp, "rogue", 5, &[], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| {
            s.initiative = Some(60);
            s.attacks.truncate(1);
            (s.attacks[0].bonus, s.attacks[0].dice) = (90, "10".into());
            s.attacks[0].on_hit = vec![ron::from_str(r#"(dice: "10", damage_type: Some(Poison))"#).unwrap()];
        });
    });
    let g = &mut game;
    for (row, took) in [("Uncanny Dodge", 10), ("No reaction", 20)] {
        assert!(until(g, 2000, |g| field(g, "react") != "-"), "{}", log(g));
        let before = g.world.hero.hp.unwrap();
        crate::fight_menu::row(g, row);
        my_turn(g);
        assert_eq!(before - g.world.hero.hp.unwrap(), took, "{row}: {}", log(g));
        assert_eq!(g.turn_command("end"), "ok");
    }
}
