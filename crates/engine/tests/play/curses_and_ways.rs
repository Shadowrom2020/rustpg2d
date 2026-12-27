//! What stays after a spell, and the way it is cast (SRD 5.2.1; the blocks and spells are the starter library's own): castings of
//! Animate Dead add up and one of them keeps hold of what is there, Remove Curse ends Bestow Curse and a creature's curse, the way
//! chosen when a spell is readied or cast from a wand, a lamia's touch, Hex's chosen ability, a Wall of Ice broken by spells and by
//! the AI, Command's window, the AI's Bless, Sanctuary and Invisibility, the flight of an orb's leap.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::ItemDef;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::SpellPart;
use rustpg_engine::srd::conditions::Buff;
use rustpg_engine::srd::{Abilities, Ability, StatBlock, StatSpell, StatSpellcasting};

use crate::areas_and_counts::meadow_with;
use crate::common::{field, frames, until, Scratch};
use crate::enemies_and_slots::{acts_like, cast, casting};
use crate::failed_saves::{alone, hero, log, on_gob, stats};
use crate::follow_ups::library;
use crate::monster_tricks::held;
use crate::multiattack::library_spells;
use crate::spell_pieces::{menu_rows, my_turn, next_turn, npc_effects, room_with, row_of};
use crate::testroom::{open, run};

fn start(name: &str) -> bool {
    crate::common::start(&format!("curses_and_ways::{name}"), 640, 360, 1.0 / 20.0)
}

pub(crate) fn lines(g: &mut Game, what: &[&str]) -> Vec<String> {
    log(g).split(" | ").filter(|l| what.iter().all(|w| l.contains(w))).map(str::to_string).collect()
}

/// `summons=`: each creature and its seconds left.
fn summons(g: &Game) -> Vec<(String, i64)> {
    let f = field(g, "summons");
    f.split(',').filter(|x| *x != "-").map(|x| (x.split(':').next().unwrap().to_string(), x.split(':').nth(2).and_then(|s| s.trim_end_matches('s').parse().ok()).unwrap_or(-1))).collect()
}

fn pick(g: &mut Game, what: &str) {
    let k = row_of(g, what);
    assert_eq!(g.turn_command(&format!("pick {k}")), "ok", "{what}: {}", log(g));
}

#[test]
fn castings_of_animate_dead_add_up_and_one_keeps_hold() {
    if !start("castings_of_animate_dead_add_up_and_one_keeps_hold") {
        return;
    }
    let tmp = Scratch::new("undead");
    let mut game = open(&tmp, "graves", 16, (6, 6), |_| {}, library_spells);
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "cleric".into(), ..Default::default() });
    g.world.hero.more_classes.clear();
    g.world.hero.level = 11;
    for id in ["animate-dead", "create-undead"] {
        g.world.hero.spells.insert(id.into());
        g.world.hero.prepared.push(id.into());
    }
    g.console_command(r#"give_item("component-pouch", 1)"#);
    g.console_command(r#"give_item("component-pouch", 1)"#);
    frames(g, 5);
    // (The list of ways the action bar opens: 0 a skeleton, 1 a zombie, 2 keep hold.)
    let way = |g: &mut Game, k: usize| {
        g.world.hero.slots_spent = [0; 9];
        assert!(g.cast_spell("animate-dead"), "{}", g.status());
        frames(g, 2);
        let picked = g.bar_pick_row(k);
        frames(g, 30);
        picked
    };
    assert!(way(g, 0), "{}", g.status());
    assert_eq!(summons(g).len(), 1, "{:?} {}", summons(g), g.status());
    let left = summons(g)[0].1;
    assert!((86_000..=86_400).contains(&left), "24 hours: {left}");
    run(g, "pass_time(10)", 10);
    assert!(way(g, 1));
    // The skeleton of the first casting is still there, with its fourteen hours.
    let two = summons(g);
    assert_eq!(two.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["skeleton", "zombie"], "{two:?}");
    assert!(two[0].1 < 14 * 3600 + 60 && two[1].1 > 86_000, "{two:?}");
    // "This use of the spell reasserts your control over up to four creatures you have animated with this spell rather than animating a
    // new creature."
    assert!(way(g, 2));
    let kept = summons(g);
    assert!(kept.len() == 2 && kept.iter().all(|s| s.1 > 86_000), "{kept:?}");
    // Nobody renews it: "The creature is under your control for 24 hours, after which it stops obeying any command you've given it". They
    // are still there, nobody's any more, and turn on the hero.
    let whole = g.world.hero.hp.unwrap();
    run(g, "pass_time(24.5)", 10);
    assert!(summons(g).is_empty(), "{:?}", summons(g));
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "{}", g.status());
    let order = field(g, "combat");
    assert!(order.contains("player"), "{order}");
    for _ in 0..8 {
        if g.world.hero.hp.unwrap() < whole {
            break;
        }
        g.turn_command("end");
        frames(g, 200);
    }
    assert!(g.world.hero.hp.unwrap() < whole, "they fight: {} {}", field(g, "combat"), log(g));
}

/// A foe's Bestow Curse / Hex on the goblin by the hero, who then ends it with Remove Curse.
#[test]
fn remove_curse_ends_a_curse_that_is_a_spell() {
    if !start("remove_curse_ends_a_curse_that_is_a_spell") {
        return;
    }
    for (id, line) in [("bestow-curse", "bestow-curse Gob slot 5 mode Extra_damage"), ("bestow-curse", "bestow-curse Gob slot 5 mode Dexterity"), ("hex", "hex Gob mode Wisdom")] {
        let tmp = Scratch::new("uncurse");
        let mut game = casting(&tmp, &[id, "remove-curse"], 1, "humanoid");
        let g = &mut game;
        for _ in 0..12 {
            g.world.hero.slots_spent = [0; 9];
            cast(g, line);
            if !on_gob(g).is_empty() {
                break;
            }
            next_turn(g);
        }
        assert!(on_gob(g).contains(id), "{line}: {} {}", npc_effects(g), log(g));
        let marks = |g: &Game| g.world.hero.effects.iter().filter(|a| matches!(a.buff, Some(Buff::HitDamage { .. }))).count();
        assert_eq!(marks(g), usize::from(!line.contains("Dexterity")), "{line}");
        // "At your touch, all curses affecting one creature or object end."
        next_turn(g);
        g.world.hero.slots_spent = [0; 9];
        cast(g, "remove-curse Gob");
        assert!(!on_gob(g).contains(id) && marks(g) == 0, "{line}: {} {}", npc_effects(g), log(g));
        if id == "hex" {
            assert_eq!(field(g, "concentration"), "-", "nobody bears it any more");
        }
    }
}

#[test]
fn a_lamias_touch_is_a_curse_of_an_hour() {
    if !start("a_lamias_touch_is_a_curse_of_an_hour") {
        return;
    }
    // "Failure: 13 (3d8) Psychic damage, and the target is cursed for 1 hour. Until the curse ends, the target has the Charmed and
    // Poisoned conditions."
    let tmp = Scratch::new("lamia");
    let block = acts_like("lamia", "Corrupting Touch", 99);
    let mut game = room_with(&tmp, "cleric", 9, &["remove-curse"], 300, |p| {
        library_spells(p);
        alone(p);
        stats(p, "goblin", |s| (s.initiative, s.speed_ft, s.actions, s.attacks) = (Some(60), 0, block.actions.clone(), Vec::new()));
    });
    let g = &mut game;
    my_turn(g);
    assert!(hero(g).contains(&"charmed") && hero(g).contains(&"poisoned"), "{:?} {}", hero(g), log(g));
    assert!(field(g, "curses").starts_with("Corrupting"), "{} {}", field(g, "curses"), log(g));
    let left = g.world.hero.effects.iter().find(|a| a.condition.is_some()).unwrap().remaining.unwrap_or(0.0);
    assert!((3500.0..=3600.0).contains(&left), "an hour: {left}");
    // Remove Curse takes the curse and what came with it.
    cast(g, "remove-curse player");
    assert!(hero(g).is_empty() && field(g, "curses") == "-", "{:?} {}", hero(g), log(g));
}

#[test]
fn a_readied_spell_and_a_wands_keep_the_way_chosen() {
    if !start("a_readied_spell_and_a_wands_keep_the_way_chosen") {
        return;
    }
    let tmp = Scratch::new("ready");
    let mut game = room_with(&tmp, "wizard", 9, &["chromatic-orb"], 900, |p| {
        held(p);
        stats(p, "giant-rat", |s| s.speed_ft = 30);
        let wand: ItemDef = ron::from_str(r#"(id: "t_wand", name: "Orb Wand", magic: Some((charges: 7, spells: [(spell: "chromatic-orb", charges: 1)])))"#).unwrap();
        p.db.items.push(wand);
    });
    let g = &mut game;
    my_turn(g);
    // Readied: the window asks for its way at once; it goes off in that one, at the first foe that comes.
    assert_eq!(g.turn_command("action ready"), "ok");
    pick(g, "Chromatic Orb");
    let menu = g.turn_command("menu");
    assert!(menu.starts_with("mode["), "{menu}");
    pick(g, "Cold");
    frames(g, 5);
    assert!(!lines(g, &["Chromatic Orb [Cold]"]).is_empty(), "{}", log(g));
    let n = lines(g, &["Chromatic Orb", "cold"]).len();
    next_turn(g);
    assert!(!lines(g, &["(readied)"]).is_empty(), "{}", log(g));
    assert!(lines(g, &["Chromatic Orb"]).iter().all(|l| !l.contains(" acid")), "{}", log(g));
    let after = lines(g, &["Chromatic Orb"]);
    assert!(lines(g, &["Chromatic Orb", "cold"]).len() >= n && after.iter().any(|l| l.contains(" > ")), "{after:?}");
    // From a wand: the same question.
    g.console_command(r#"give_item("t_wand", 1)"#);
    frames(g, 3);
    assert_eq!(g.turn_command("use t_wand"), "ok", "{}", log(g));
    pick(g, "Orb Wand");
    let menu = g.turn_command("menu");
    assert!(menu.starts_with("mode[") && menu.contains("Thunder"), "{menu}");
    pick(g, "Thunder");
    let slots = g.world.hero.slots_spent;
    assert_eq!(g.turn_command("cast chromatic-orb Gob mode Thunder"), "ok", "{}", log(g));
    frames(g, 30);
    assert!(!lines(g, &["Chromatic Orb [Thunder]"]).is_empty(), "{}", log(g));
    assert_eq!((g.world.hero.slots_spent, field(g, "charges").contains("t_wand:6/7")), (slots, true), "{}", field(g, "charges"));
}

#[test]
fn hex_spoils_the_checks_of_the_ability_chosen() {
    if !start("hex_spoils_the_checks_of_the_ability_chosen") {
        return;
    }
    // "Also, choose one ability when you cast the spell. The target has Disadvantage on ability checks made with the chosen ability."
    let tmp = Scratch::new("hex");
    let mut game = casting(&tmp, &["hex"], 10, "humanoid");
    let g = &mut game;
    g.turn_command("action magic");
    let k = row_of(g, "Hex");
    assert_eq!(g.turn_command(&format!("pick {k}")), "ok");
    let rows = menu_rows(g);
    assert!(rows.len() == 6 && rows[1].contains("Dexterity"), "{rows:?}");
    pick(g, "Dexterity");
    cast(g, "hex Gob mode Dexterity");
    assert!(!lines(g, &["Hex [Dexterity]"]).is_empty() && on_gob(g).contains("buff:hex"), "{} {}", npc_effects(g), log(g));
    // A monster's Hex: the hero is stronger than nimble, so Strength.
    let tmp = Scratch::new("hexed");
    let magic = StatSpellcasting { ability: Ability::Cha, dc: 15, attack: 7, spells: vec![StatSpell { spell: "hex".into(), level: 1, innate: true, per_day: 1, ..Default::default() }], ..Default::default() };
    let mut game = room_with(&tmp, "fighter", 5, &[], 900, |p| {
        held(p);
        stats(p, "goblin", |s| (s.initiative, s.spellcasting) = (Some(60), Some(magic.clone())));
    });
    let g = &mut game;
    my_turn(g);
    let on_hero: Vec<Ability> = g.world.hero.effects.iter().filter_map(|e| if let Some(Buff::Disadvantage { checks: true, ability, .. }) = &e.buff { *ability } else { None }).collect();
    // (Strength 16 against Dexterity 12.)
    assert_eq!(on_hero, [Ability::Str], "{}", log(g));
}

#[test]
fn a_wall_of_ice_breaks_under_spells() {
    if !start("a_wall_of_ice_breaks_under_spells") {
        return;
    }
    let tmp = Scratch::new("ice_spells");
    let mut game = casting(&tmp, &["wall-of-ice", "fire-bolt", "ray-of-frost", "fireball"], 10, "humanoid");
    let g = &mut game;
    cast(g, "wall-of-ice 6 5");
    assert!(field(g, "areas").contains("wall-of-ice:"), "{}", field(g, "areas"));
    let wall = |g: &Game| g.breakable_tiles();
    let first = wall(g);
    assert!(!first.is_empty(), "{}", field(g, "areas"));
    // "AC 12 ... Vulnerability to Fire damage ... Immunity to Cold": a bolt of frost does nothing, one of fire twice its dice.
    next_turn(g);
    let t = *first.iter().min_by_key(|t| (t.0 - 3).abs().max((t.1 - 6).abs())).unwrap();
    for (spell, hurts) in [("ray-of-frost", false), ("fire-bolt", true)] {
        let mut seen = false;
        for _ in 0..12 {
            let n = lines(g, &["Wall of Ice", "hit, "]).len();
            assert_eq!(g.turn_command(&format!("cast {spell} {} {}", t.0, t.1)), "ok", "{t:?} {}", log(g));
            frames(g, 30);
            let l = lines(g, &["Wall of Ice", "hit, "]);
            next_turn(g);
            if l.len() > n {
                let dealt: i32 = l.last().unwrap().rsplit("hit, ").next().unwrap().trim().parse().unwrap();
                assert!((dealt > 0) == hurts && dealt % 2 == 0, "{spell}: {l:?}");
                seen = true;
                break;
            }
        }
        assert!(seen, "{spell} never hit: {}", log(g));
    }
    // A Fireball takes every section it touches: 8d6 fire, twice, is more than 30.
    g.world.hero.slots_spent = [0; 9];
    let (before, broken) = (wall(g).len(), lines(g, &["a section is destroyed"]).len());
    cast(g, &format!("fireball {} {}", t.0, t.1));
    assert!(wall(g).len() < before && lines(g, &["a section is destroyed"]).len() > broken, "{} {}", wall(g).len(), log(g));
}

#[test]
fn the_ai_breaks_through_a_wall_that_shuts_it_off() {
    if !start("the_ai_breaks_through_a_wall_that_shuts_it_off") {
        return;
    }
    let tmp = Scratch::new("ice_ai");
    let mut game = room_with(&tmp, "wizard", 20, &["wall-of-ice"], 900, |p| {
        held(p);
        for id in ["goblin", "giant-rat"] {
            stats(p, id, |s| {
                (s.speed_ft, s.abilities) = (30, Abilities([10; 6]));
                s.attacks.retain(|a| a.range_ft == 0);
                s.attacks.iter_mut().for_each(|a| (a.bonus, a.dice) = (90, "40".into()));
            });
        }
    });
    let g = &mut game;
    my_turn(g);
    // (The hero shut in on every side: a wall across the room, and the room is 12 tiles high.)
    cast(g, "wall-of-ice 6 5");
    assert!(!g.breakable_tiles().is_empty(), "{}", field(g, "areas"));
    let n = g.breakable_tiles().len();
    for _ in 0..8 {
        if g.breakable_tiles().len() < n {
            break;
        }
        next_turn(g);
        g.world.hero.hp = Some(1000);
    }
    assert!(g.breakable_tiles().len() < n && !lines(g, &["Wall of Ice", "hit, "]).is_empty(), "{} {}", field(g, "areas"), log(g));
}

#[test]
fn commands_window_says_what_each_word_does() {
    if !start("commands_window_says_what_each_word_does") {
        return;
    }
    let tmp = Scratch::new("command_window");
    let mut game = casting(&tmp, &["command"], 1, "humanoid");
    let g = &mut game;
    g.turn_command("action magic");
    pick(g, "Command");
    let (title, details) = g.fight_menu_text().unwrap();
    assert_eq!((title.as_str(), details.len()), ("Command: What do you command?", 5));
    assert!(details.iter().all(|d| d.len() > 12) && details.iter().collect::<std::collections::BTreeSet<_>>().len() == 5, "{details:?}");
}

/// A priest whose only spell is `spell`, with two guards of its side: the foes of the meadow are three of a kind.
fn caster(spell: &str, level: u32) -> StatSpellcasting {
    StatSpellcasting { ability: Ability::Wis, dc: 12, attack: 4, spells: vec![StatSpell { spell: spell.into(), level, innate: true, per_day: 1, ..Default::default() }], ..Default::default() }
}

#[test]
fn the_ai_blesses_its_side_as_a_fight_begins() {
    if !start("the_ai_blesses_its_side_as_a_fight_begins") {
        return;
    }
    let tmp = Scratch::new("ai_bless");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        held(p);
        stats(p, "goblin", |s| (s.initiative, s.spellcasting) = (Some(60), Some(caster("bless", 1))));
    });
    let g = &mut game;
    my_turn(g);
    let all = npc_effects(g);
    assert!(["Gob:", "RatA:", "RatB:"].iter().all(|w| all.split('"').any(|x| x.starts_with(w) && x.contains("bless"))), "{all} {}", log(g));
    // Once: it is over with its use, and it fights.
    let n = lines(g, &["Bless"]).len();
    next_turn(g);
    assert_eq!(lines(g, &["Goblin Archer: Bless"]).len(), n.min(1), "{}", log(g));
}

#[test]
fn the_ai_shelters_an_ally_that_is_going_down() {
    if !start("the_ai_shelters_an_ally_that_is_going_down") {
        return;
    }
    // A companion with Sanctuary; the other lies dying beside the foe.
    let tmp = Scratch::new("ai_sanctuary");
    let mut beast: StatBlock = acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0);
    (beast.speed_ft, beast.actions) = (0, Vec::new());
    beast.attacks = vec![ron::from_str(r#"(name: "Maul", bonus: 90, dice: "72", damage_type: Some(Bludgeoning), reach_ft: 5)"#).unwrap()];
    let mut game = meadow_with(&tmp, (9, 9), [(9, 5), (13, 6)], &beast, |s| {
        (s.spellcasting, s.speed_ft) = (Some(caster("sanctuary", 1)), 0);
        s.attacks.clear();
    });
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    my_turn(g);
    assert!(!npc_effects(g).contains("sanctuary"), "before its turn: {}", npc_effects(g));
    // (Fen is badly hurt by now, next to the foe.)
    next_turn(g);
    let l = log(g);
    assert!(l.contains("Sanctuary") && npc_effects(g).split('"').any(|x| x.starts_with("fen:") && x.contains("sanctuary")), "{} {l}", npc_effects(g));
}

/// Hex goes over to another once the first is down (SRD 5.2.1): a foe's does so by itself.
#[test]
fn the_ai_lays_its_hex_on_another() {
    if !start("the_ai_lays_its_hex_on_another") {
        return;
    }
    let tmp = Scratch::new("ai_hex");
    let mut beast: StatBlock = acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0);
    (beast.speed_ft, beast.actions, beast.spellcasting) = (0, Vec::new(), Some(caster("hex", 1)));
    beast.attacks = vec![ron::from_str(r#"(name: "Maul", bonus: 90, dice: "900", damage_type: Some(Bludgeoning), reach_ft: 5)"#).unwrap()];
    let mut game = meadow_with(&tmp, (9, 9), [(9, 5), (13, 6)], &beast, |s| s.speed_ft = 0);
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    for _ in 0..4 {
        my_turn(g);
        if lines(g, &["Hex [", "again"]).len() == 1 {
            break;
        }
        g.turn_command("end");
    }
    let cast = lines(g, &["Hex ["]);
    assert!(cast.len() == 2 && cast[0].contains("slot 1") && cast[1].contains("again"), "{cast:?} {}", log(g));
}

#[test]
fn the_ai_hides_one_nearly_beaten_and_its_blow_shows_it_again() {
    if !start("the_ai_hides_one_nearly_beaten_and_its_blow_shows_it_again") {
        return;
    }
    let tmp = Scratch::new("ai_invisible");
    let mut game = room_with(&tmp, "wizard", 5, &["fire-bolt"], 300, |p| {
        held(p);
        stats(p, "goblin", |s| {
            (s.initiative, s.spellcasting, s.hp) = (Some(-60), Some(caster("invisibility", 2)), 60);
            s.attacks.iter_mut().for_each(|a| a.bonus = 90);
        });
        // (One that stands its ground however hurt it is.)
        for c in p.db.characters.iter_mut() {
            if let rustpg_engine::defs::Behavior::Chase { flee_below, .. } = &mut c.behavior {
                *flee_below = 0.0;
            }
        }
        // (A bolt that takes three quarters of it.)
        for part in p.db.spells.iter_mut().filter(|d| d.id == "fire-bolt").flat_map(|d| d.parts.iter_mut()) {
            if let SpellPart::Damage { by_level, .. } = part {
                by_level.iter_mut().for_each(|x| x.1 = "45".into());
            }
        }
    });
    let g = &mut game;
    my_turn(g);
    assert!(!on_gob(g).contains("invisible"), "unhurt it fights: {}", log(g));
    assert_eq!(g.turn_command("cast fire-bolt Gob"), "ok");
    frames(g, 30);
    next_turn(g);
    assert!(on_gob(g).contains("invisible"), "{} {}", npc_effects(g), log(g));
    // "The spell ends early immediately after the target makes an attack roll, deals damage, or casts a spell."
    next_turn(g);
    assert!(!on_gob(g).contains("invisible"), "{} {}", npc_effects(g), log(g));
    assert!(!lines(g, &["Invisibility ends"]).is_empty(), "{}", log(g));
}

#[test]
fn an_orbs_leap_is_seen_flying() {
    if !start("an_orbs_leap_is_seen_flying") {
        return;
    }
    let tmp = Scratch::new("orb_flight");
    let mut game = casting(&tmp, &["chromatic-orb"], 1, "humanoid");
    let g = &mut game;
    g.turn_command("fast off");
    for _ in 0..8 {
        g.world.hero.slots_spent = [0; 9];
        let n = lines(g, &["leaps to"]).len();
        assert_eq!(g.turn_command("cast chromatic-orb Gob slot 9 mode Cold"), "ok");
        let leaps = lines(g, &["leaps to"]).len() - n;
        if leaps > 0 {
            // The orb and each of its leaps, one after the other: the later ones wait for those before.
            let shots = g.shots_waiting();
            assert_eq!(shots.len(), leaps + 1, "{shots:?}");
            assert!(shots.windows(2).all(|w| w[1] > w[0]), "{shots:?}");
            assert!(until(g, 200, |g| g.shots_waiting().is_empty()));
            return;
        }
        frames(g, 60);
        next_turn(g);
    }
    panic!("never leapt: {}", log(g));
}

/// "While cursed, the target gains no benefit from finishing a Short or Long Rest" (a rakshasa's); a short one only (an incubus's).
#[test]
fn a_cursed_touch_spoils_the_rest() {
    if !start("a_cursed_touch_spoils_the_rest") {
        return;
    }
    for (id, name) in [("rakshasa", "Cursed Touch"), ("incubus", "Restless Touch")] {
        let on_hit = library(id).attacks.into_iter().find(|a| a.name == name).unwrap().on_hit;
        let tmp = Scratch::new("touch");
        let mut game = open(&tmp, "touched", 16, (4, 6), |_| {}, |_| {});
        let g = &mut game;
        let Some(Buff::Curse { does, name: n }) = on_hit[0].after.buff.clone() else { panic!("{id}: no curse") };
        assert_eq!((n.as_str(), does.no_short_rest, does.no_rest), (name, true, id == "rakshasa"));
        g.world.hero.effects.push(rustpg_engine::srd::conditions::ActiveCondition { buff: Some(Buff::Curse { does, name: n }), remaining: Some(86_400.0), source: format!("curse:{name}"), ..Default::default() });
        g.world.person.own.max_hp = 40;
        g.world.hero.hp = Some(10);
        run(g, "long_rest()", 60);
        assert_eq!(g.world.hero.hp == Some(10), id == "rakshasa", "{id}: {:?}", g.world.hero.hp);
    }
}
