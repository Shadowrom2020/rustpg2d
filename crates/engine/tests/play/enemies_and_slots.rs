//! Whom a monster's action takes and what it does to them, and what a spell does as its text says (SRD 5.2.1; the blocks and the
//! spells are the starter library's own): a roar its enemies alone hear, a song Humanoids and Giants hear, a breath that pushes, a
//! throw across the field; a spell larger or stronger from a higher slot, held by vines till they are broken, a wall nobody sees
//! through, a beam that is moved, a cloud that drifts, Confusion's d10, a higher hit point maximum, a short rest by a prayer.

use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::conditions;
use rustpg_engine::srd::statblock::Size;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::areas_and_counts::{companion_hp, meadow, saves};
use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, hero, log, stats};
use crate::follow_ups::library;
use crate::monster_tricks::held;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("enemies_and_slots::{name}"), 640, 360, 1.0 / 20.0)
}

/// The goblin has `id`'s action `name` alone, which nobody saves against (`dc` 99) or everybody does (0), and acts first.
pub(crate) fn acts_like(id: &str, name: &str, dc: i32) -> StatBlock {
    let mut b = library(id);
    b.actions.retain(|a| a.name == name);
    assert_eq!(b.actions.len(), 1, "{id} {name}");
    (b.actions[0].dc, b.actions[0].legendary_only) = (dc, false);
    b.attacks.clear();
    b.multiattack_of.clear();
    (b.legendary, b.legendary_points) = (Vec::new(), 0);
    b
}

/// The test room with the goblin's one action, `rats` the rats' creature type; played until the hero's first turn.
fn faced(tmp: &Scratch, id: &str, name: &str, dc: i32, rats: &str) -> Game {
    faced_with(tmp, &acts_like(id, name, dc), rats)
}

fn faced_with(tmp: &Scratch, b: &StatBlock, rats: &str) -> Game {
    let mut game = room_with(tmp, "fighter", 5, &[], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| (s.initiative, s.speed_ft, s.actions, s.attacks) = (Some(60), 0, b.actions.clone(), Vec::new()));
        stats(p, "giant-rat", |s| (s.creature_type, s.speed_ft) = (rats.into(), 1));
    });
    my_turn(&mut game);
    game
}

fn hp(g: &Game) -> i32 {
    g.world.hero.hp.unwrap()
}

fn tile(g: &Game) -> (i32, i32) {
    let t = field(g, "tile");
    let mut n = t.trim_matches(['(', ')']).split(',').map(|x| x.parse().unwrap());
    (n.next().unwrap(), n.next().unwrap())
}

#[test]
fn a_roar_its_enemies_alone_hear() {
    if !start("a_roar_its_enemies_alone_hear") {
        return;
    }
    // "each enemy in a 30-foot Emanation": the rats of its own side are in it. "Frightened and Incapacitated".
    let tmp = Scratch::new("baleful");
    let mut game = faced(&tmp, "rakshasa", "Baleful Command", 99, "beast");
    let g = &mut game;
    assert_eq!(saves(g, "WIS"), 1, "{}", log(g));
    assert!(log(g).contains(": Baleful Command") && !npc_effects(g).contains("frightened"), "{}", npc_effects(g));
    for (id, name) in [("sphinx-of-valor", "First Roar"), ("sphinx-of-lore", "Mind-Rending Roar"), ("planetar", "Holy Burst")] {
        let tmp = Scratch::new("roar");
        let mut game = faced(&tmp, id, name, 99, "beast");
        let g = &mut game;
        let ability = if name == "Holy Burst" { "DEX" } else { "WIS" };
        assert_eq!((log(g).contains(&format!(": {name}")), saves(g, ability)), (true, 1), "{id}: {}", log(g));
    }
    // The harpy's song: "each Humanoid and Giant". The rats beside it hear it when they are humanoid: the AI doesn't sing then.
    for (rats, sung) in [("beast", 1), ("humanoid", 0)] {
        let tmp = Scratch::new("song");
        let mut game = faced(&tmp, "harpy", "Luring Song", 99, rats);
        let g = &mut game;
        assert_eq!((hero(g).contains(&"charmed"), saves(g, "WIS")), (sung == 1, sung), "rats {rats}: {:?} {}", hero(g), log(g));
    }
    // Whoever saved is immune to it from then on: it isn't sung for the hero again.
    let tmp = Scratch::new("deaf");
    let mut game = faced(&tmp, "harpy", "Luring Song", 0, "beast");
    let g = &mut game;
    next_turn(g);
    next_turn(g);
    assert_eq!((saves(g, "WIS"), log(g).matches(": Luring Song |").count()), (1, 1), "{}", log(g));
    // The lich's Disrupt Life: "each creature that isn't an Undead"; the vrock's screech: "demons succeed automatically" (both
    // reach the rats here): the AI, which spares its own side, uses them only beside those they do nothing to.
    for (id, name, rats, used) in [("lich", "Disrupt Life", "undead", true), ("lich", "Disrupt Life", "beast", false), ("vrock", "Stunning Screech", "fiend (demon)", true), ("vrock", "Stunning Screech", "fiend", false)] {
        let tmp = Scratch::new("not_them");
        let mut b = acts_like(id, name, 99);
        b.actions[0].area.as_mut().unwrap().feet = 60;
        let mut game = faced_with(&tmp, &b, rats);
        let g = &mut game;
        assert_eq!((hp(g) < 1000, saves(g, "CON")), (used, used as usize), "{id} {rats}: {}", log(g));
    }
}

#[test]
fn a_breath_pushes_and_a_kraken_throws() {
    if !start("a_breath_pushes_and_a_kraken_throws") {
        return;
    }
    // "pushed up to 30 feet straight away from the dragon and has the Prone condition": six tiles.
    let tmp = Scratch::new("repulsion");
    let mut game = meadow(&tmp, (12, 6), [(2, 1), (2, 12)], &acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 99));
    let g = &mut game;
    my_turn(g);
    assert!(log(g).contains(": Repulsion Breath") && log(g).contains("Alex: Prone"), "{}", log(g));
    assert_eq!(tile(g), (6, 6), "{}", log(g));

    // The giant ape's boulder: "If the target is a Large or smaller creature, it has the Prone condition" (here: a Small one).
    for (size, prone) in [(Size::Large, true), (Size::Small, false)] {
        let tmp = Scratch::new("boulder");
        let mut ape = acts_like("giant-ape", "Boulder Toss", 99);
        assert_eq!(ape.actions[0].effect_size, Some(Size::Large));
        ape.actions[0].effect_size = Some(size);
        let mut game = meadow(&tmp, (9, 6), [(2, 1), (2, 12)], &ape);
        let g = &mut game;
        my_turn(g);
        assert_eq!((hp(g) < 1000, log(g).contains("Alex: Prone")), (true, prone), "{}", log(g));
    }

    // The djinni's whirlwind: Restrained by the first failure, the damage at the start of a later turn.
    let tmp = Scratch::new("djinni");
    let mut game = meadow(&tmp, (9, 6), [(2, 1), (2, 12)], &acts_like("djinni", "Create Whirlwind", 99));
    let g = &mut game;
    my_turn(g);
    assert!(log(g).contains("99 failed, Restrained"), "{}", log(g));

    // The kraken's Fling: "throws a Large or smaller creature Grappled by it to a space it can see within 60 feet of itself", there
    // "the creature thrown and each creature in the destination space" save.
    let tmp = Scratch::new("thrown");
    let kraken = library("kraken");
    let mut beast = acts_like("kraken", "Fling", 99);
    beast.attacks = library("goblin").attacks;
    beast.attacks.retain(|a| a.range_ft == 0);
    beast.attacks[0].bonus = 90;
    beast.attacks[0].on_hit = kraken.attacks.iter().find(|a| a.name == "Tentacle").unwrap().on_hit.clone();
    beast.size = Size::Medium;
    let mut game = meadow(&tmp, (13, 6), [(5, 6), (5, 7)], &beast);
    let g = &mut game;
    my_turn(g);
    assert!(hero(g).contains(&"grappled"), "{:?} {}", hero(g), log(g));
    for who in ["kit", "fen"] {
        g.turn_command(&format!("ai {who} on"));
    }
    let (from, before) = (tile(g), hp(g));
    for _ in 0..3 {
        if log(g).contains(": thrown") {
            break;
        }
        next_turn(g);
    }
    assert!(log(g).contains(": thrown") && !hero(g).contains(&"grappled") && log(g).contains("Alex: Prone") && hp(g) < before, "{:?} {}", hero(g), log(g));
    assert!((tile(g).0 - from.0).abs() >= 4, "{from:?} to {:?}: {}", tile(g), log(g));
    assert_eq!(saves(g, "DEX"), 2, "the hero and the guard they came down on: {}", log(g));
}

#[test]
fn three_actions_that_were_missing_are_used() {
    if !start("three_actions_that_were_missing_are_used") {
        return;
    }
    for (id, name, has, hurts) in [("cloaker", "Moan", Some("frightened"), false), ("half-dragon", "Dragon's Breath", None, true), ("nalfeshnee", "Horror Nimbus", Some("frightened"), true)] {
        let tmp = Scratch::new("missing");
        // (Nobody of its own side near: the Moan and the Nimbus take "each creature".)
        let mut game = meadow(&tmp, (12, 6), [(2, 1), (2, 12)], &acts_like(id, name, 99));
        let g = &mut game;
        my_turn(g);
        assert!(log(g).contains(&format!(": {name}")), "{id}: {}", log(g));
        assert!(has.is_none_or(|c| hero(g).contains(&c)) && (hp(g) < 1000) == hurts, "{id}: {:?} {} {}", hero(g), hp(g), log(g));
    }
}

/// The room with foes who stand still and hurt nobody, `wis` and the like all `score`, the caster of level 20 knowing `spells`.
pub(crate) fn casting(tmp: &Scratch, spells: &[&str], score: i32, kind: &str) -> Game {
    let mut game = room_with(tmp, "wizard", 20, spells, 900, |p| {
        held(p);
        for id in ["goblin", "giant-rat"] {
            stats(p, id, |s| (s.abilities, s.creature_type, s.speed_ft) = (Abilities([score; 6]), kind.into(), 1));
        }
    });
    my_turn(&mut game);
    game
}

pub(crate) fn cast(g: &mut Game, line: &str) {
    assert_eq!(g.turn_command(&format!("cast {line}")), "ok", "{line}: {}", log(g));
    frames(g, 30);
}

/// How many tiles the area of `id` covers.
fn tiles(g: &Game, id: &str) -> usize {
    field(g, "areas").split(&format!("{id}:")).nth(1).and_then(|x| x.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0)
}

#[test]
fn a_higher_slot_makes_it_larger() {
    if !start("a_higher_slot_makes_it_larger") {
        return;
    }
    // "The fog's radius increases by 20 feet for each spell slot level above 1."
    let of = |slot: u32| {
        let tmp = Scratch::new("fog");
        let mut game = casting(&tmp, &["fog-cloud"], 1, "humanoid");
        cast(&mut game, &format!("fog-cloud 12 1 slot {slot}"));
        tiles(&game, "fog-cloud")
    };
    let (first, second) = (of(1), of(2));
    assert!(first > 0 && second as f32 > first as f32 * 1.5, "{first} {second}");
}

#[test]
fn vines_hold_until_they_are_broken() {
    if !start("vines_hold_until_they_are_broken") {
        return;
    }
    // Entangle: no save at the end of its turns; "a Strength (Athletics) check against your spell save DC" as an action.
    let tmp = Scratch::new("entangle");
    let mut game = casting(&tmp, &["entangle"], 1, "humanoid");
    let g = &mut game;
    cast(g, "entangle 10 6 slot 1");
    assert_eq!(npc_effects(g).matches("restrained").count(), 2, "{}", npc_effects(g));
    next_turn(g);
    assert_eq!(saves(g, "STR"), 2, "only the first save: {}", log(g));

    // "Each creature (other than you) in the area": the goblin beside the caster is caught, the caster isn't.
    let tmp = Scratch::new("other_than_you");
    let mut game = casting(&tmp, &["entangle"], 1, "humanoid");
    let g = &mut game;
    g.world.person.abilities = Abilities([1, 12, 30, 20, 20, 20]);
    cast(g, "entangle 4 6 slot 1");
    assert_eq!((saves(g, "STR"), hero(g).contains(&"restrained"), npc_effects(g).matches("restrained").count()), (1, false, 1), "{:?} {}", hero(g), log(g));

    // What holds with vines or webs is broken with the action (*Escape* in the place of *Grapple*): Web takes its caster too.
    let tmp = Scratch::new("broken");
    let mut game = casting(&tmp, &["web"], 1, "humanoid");
    let g = &mut game;
    g.world.person.abilities = Abilities([1, 1, 30, 30, 20, 20]);
    cast(g, "web 3 6 slot 2");
    for _ in 0..12 {
        if hero(g).contains(&"restrained") {
            break;
        }
        next_turn(g);
    }
    assert!(hero(g).contains(&"restrained"), "{:?} {}", hero(g), log(g));
    g.world.person.abilities = Abilities([30, 1, 30, 20, 20, 20]);
    for _ in 0..12 {
        next_turn(g);
        assert_eq!(g.turn_command("action grapple"), "ok", "{}", log(g));
        frames(g, 4);
        if !hero(g).contains(&"restrained") {
            break;
        }
    }
    assert!(!hero(g).contains(&"restrained"), "{:?} {}", hero(g), log(g));

    // Ensnaring Strike: "1d6 Piercing damage at the start of each of its turns", no save against it.
    let tmp = Scratch::new("ensnaring");
    let mut game = casting(&tmp, &["ensnaring-strike"], 1, "humanoid");
    let g = &mut game;
    for _ in 0..12 {
        if g.turn_command("attack Gob") == "ok" && until(g, 60, |g| field(g, "react").contains("smite_spell")) {
            break;
        }
        next_turn(g);
    }
    let menu = g.turn_command("menu");
    let k = menu.split(['[', '|']).skip(1).position(|r| r.contains("Ensnaring Strike")).unwrap_or_else(|| panic!("{menu} {}", log(g)));
    assert_eq!(g.turn_command(&format!("pick {k}")), "ok");
    frames(g, 4);
    assert!(npc_effects(g).contains("restrained"), "{} {}", npc_effects(g), log(g));
    next_turn(g);
    next_turn(g);
    // (The one save as it is hit; what it takes at the start of its turns comes without one.)
    let hurt = log(g).split(" | ").filter(|l| l.starts_with("Goblin Archer: Ensnaring Strike ")).count();
    assert!(hurt >= 1 && saves(g, "STR") == 1, "{hurt}: {}", log(g));

    // Gust of Wind: "each creature in the Line must succeed on a Strength saving throw or be pushed 15 feet"; turned later.
    let tmp = Scratch::new("gust");
    let mut game = casting(&tmp, &["gust-of-wind"], 1, "humanoid");
    let g = &mut game;
    cast(g, "gust-of-wind 10 6 slot 2");
    assert!(saves(g, "STR") >= 1, "the first save: {}", log(g));
    next_turn(g);
    cast(g, "gust-of-wind 3 10 slot 0");
}

#[test]
fn a_mind_and_what_it_sees() {
    if !start("a_mind_and_what_it_sees") {
        return;
    }
    // Hypnotic Pattern takes who sees it: not a blinded one.
    let tmp = Scratch::new("hypnotic");
    let mut game = casting(&tmp, &["hypnotic-pattern"], 1, "humanoid");
    let g = &mut game;
    g.console_command(r#"apply_condition("RatA", "blinded", 600)"#);
    frames(g, 2);
    assert!(npc_effects(g).contains("blinded"), "{}", npc_effects(g));
    cast(g, "hypnotic-pattern 11 7 slot 3");
    assert!(log(g).contains("can't see it") && npc_effects(g).matches("incapacitated").count() == 1, "{} {}", npc_effects(g), log(g));

    // Calm Emotions: "must succeed on a Charisma saving throw": a foe saves, the caster doesn't.
    let tmp = Scratch::new("calm");
    let mut game = casting(&tmp, &["calm-emotions"], 1, "humanoid");
    let g = &mut game;
    cast(g, "calm-emotions 4 6 slot 2");
    assert_eq!(saves(g, "CHA"), 1, "{}", log(g));

    // Slow: who failed the save is said.
    let tmp = Scratch::new("slow_said");
    let mut game = casting(&tmp, &["slow"], 1, "humanoid");
    let g = &mut game;
    cast(g, "slow 10 6 slot 3");
    assert!(log(g).split(" | ").any(|l| l.contains("WIS") && l.contains("failed") && l.contains("Slow")), "{}", log(g));

    // Confusion: the d10 says what each does at the start of its turn; no Bonus Action, no Incapacitated.
    let tmp = Scratch::new("confusion");
    let mut game = casting(&tmp, &["confusion"], 1, "humanoid");
    let g = &mut game;
    cast(g, "confusion 10 6 slot 4");
    assert!(!npc_effects(g).contains("incapacitated"), "{}", npc_effects(g));
    for _ in 0..6 {
        next_turn(g);
    }
    let l = log(g);
    let seen: Vec<&str> = l.split(" | ").filter(|x| x.contains("confused, ")).collect();
    assert!(seen.len() >= 10, "{l}");
    for x in seen {
        let n: u32 = x.rsplit('(').next().unwrap().trim_end_matches(')').parse().unwrap();
        let does = match n {
            1 => "wanders off",
            2..=6 => "does nothing",
            7 | 8 => "strikes at random",
            _ => "but knows what it does",
        };
        assert!(x.contains(does), "{x}");
    }
}

#[test]
fn damage_by_kind_distance_and_turn() {
    if !start("damage_by_kind_distance_and_turn") {
        return;
    }
    // Blight: "A Plant creature automatically fails the save", whatever it would roll.
    for (kind, fails) in [("plant", true), ("humanoid", false)] {
        let tmp = Scratch::new("blight");
        let mut game = casting(&tmp, &["blight"], 30, kind);
        let g = &mut game;
        g.world.person.abilities = Abilities([10, 10, 30, 1, 1, 1]);
        cast(g, "blight Gob slot 4");
        let auto = log(g).contains("CON failed");
        assert_eq!(auto, fails, "{kind}: {}", log(g));
    }
    // Chain Lightning: "three other targets of your choice, each of which must be within 30 feet of the first": the goblin and the
    // rats stand 30 feet apart; aimed at a rat that stands beside another, all three are struck.
    let tmp = Scratch::new("chain");
    let mut game = casting(&tmp, &["chain-lightning"], 1, "humanoid");
    let g = &mut game;
    cast(g, "chain-lightning RatA slot 6");
    assert_eq!(saves(g, "DEX"), 3, "{}", log(g));

    // Moonbeam: "you can take a Magic action on later turns to move the Cylinder up to 60 feet"; it burns whom it comes over.
    let tmp = Scratch::new("moonbeam");
    let mut game = casting(&tmp, &["moonbeam"], 1, "humanoid");
    let g = &mut game;
    cast(g, "moonbeam 12 1 slot 2");
    assert_eq!(saves(g, "CON"), 0, "nobody there: {}", log(g));
    next_turn(g);
    assert_eq!(g.turn_command("cast moonbeam 12 1 slot 0"), "It is there already");
    cast(g, "moonbeam 10 6 slot 0");
    assert_eq!(saves(g, "CON"), 2, "{}", log(g));
    // (And at the end of each of their turns.)
    next_turn(g);
    assert_eq!(saves(g, "CON"), 4, "{}", log(g));

    // Cloudkill: "The Sphere moves 10 feet away from you at the start of each of your turns."
    let tmp = Scratch::new("cloudkill");
    let mut game = casting(&tmp, &["cloudkill"], 1, "humanoid");
    let g = &mut game;
    cast(g, "cloudkill 12 1 slot 5");
    next_turn(g);
    assert!(log(g).contains("Cloudkill: moves 10 ft"), "{}", log(g));

    // Weird: 10d10 at once, 5d10 at the end of each of its turns.
    let tmp = Scratch::new("weird");
    let mut game = casting(&tmp, &["weird"], 1, "humanoid");
    let g = &mut game;
    cast(g, "weird 10 6 slot 9");
    next_turn(g);
    assert_eq!(log(g).matches("Giant Rat: Weird ").count(), 2, "{}", log(g));

    // Guardian of Faith: "The guardian vanishes when it has dealt a total of 60 damage."
    let tmp = Scratch::new("guardian");
    let mut game = casting(&tmp, &["guardian-of-faith"], 1, "humanoid");
    let g = &mut game;
    cast(g, "guardian-of-faith 6 6 slot 4");
    for _ in 0..5 {
        next_turn(g);
    }
    assert!(!field(g, "areas").contains("guardian-of-faith") && log(g).contains("Guardian of Faith ends"), "{} {}", field(g, "areas"), log(g));
}

#[test]
fn nobody_sees_through_a_wall_of_fire() {
    if !start("nobody_sees_through_a_wall_of_fire") {
        return;
    }
    let tmp = Scratch::new("opaque");
    let mut game = casting(&tmp, &["wall-of-fire"], 1, "humanoid");
    let g = &mut game;
    cast(g, "wall-of-fire 7 6 slot 4");
    next_turn(g);
    assert_eq!(field(g, "sight"), "RatA:unseen:wall,RatB:unseen:wall,Gob:clear");
}

#[test]
fn a_higher_maximum_and_a_prayers_short_rest() {
    if !start("a_higher_maximum_and_a_prayers_short_rest") {
        return;
    }
    // Aid: "Hit Point maximum and current Hit Points increase by 5"; Heroes' Feast: "by 2d10, and it gains the same number".
    let harmless = StatBlock { attacks: Vec::new(), actions: Vec::new(), ..library("goblin") };
    let tmp = Scratch::new("aid_max");
    let mut game = meadow(&tmp, (5, 6), [(6, 6), (6, 7)], &harmless);
    let g = &mut game;
    my_turn(g);
    let most = |g: &Game| -> i32 { g.status().split("|hp:").nth(1).and_then(|x| x.split(['/', '|']).nth(1)?.parse().ok()).unwrap() };
    let max = most(g);
    g.world.hero.hp = Some(max);
    let before = companion_hp(g, "kit");
    g.world.hero.spells.insert("aid".into());
    g.world.hero.prepared.push("aid".into());
    cast(g, "aid player slot 3");
    assert_eq!((most(g), hp(g), companion_hp(g, "kit"), g.world.hero.temp_hp), (max + 10, max + 10, before + 10, 0), "{}", log(g));
    // It is over: the maximum is what it was, and no more than that is left.
    let source = g.world.hero.effects.iter().find(|a| a.source.starts_with("aid")).map(|a| a.source.clone()).unwrap();
    conditions::remove_source(&mut g.world.hero.effects, &source);
    frames(g, 2);
    assert_eq!((most(g), hp(g)), (max, max));
}

#[test]
fn a_prayer_gives_a_short_rest_once() {
    if !start("a_prayer_gives_a_short_rest_once") {
        return;
    }
    // "gain the benefits of a Short Rest", "can't be affected by this spell again until that creature finishes a Long Rest".
    let tmp = Scratch::new("prayer");
    let mut game = crate::outside_fights::room(&tmp, false, None, 1);
    let g = &mut game;
    crate::multiattack::library_spells(&mut g.project);
    (g.world.hero.level, g.world.person.own.max_hp) = (5, 200);
    let hours = g.world.total_hours();
    assert_eq!(g.cast_out_of_fight("prayer-of-healing", None, true), Ok(()));
    assert!(until(g, 200, |g| field(g, "rest").starts_with("short:5/5")), "{} {}", field(g, "rest"), g.status());
    let healed = hp(g);
    assert!(healed > 1, "2d8 first");
    inject(&[], &[KeyCode::Enter]);
    frames(g, 1);
    inject(&[], &[]);
    frames(g, 2);
    assert!(field(g, "rest").starts_with("short:4/5") && hp(g) > healed, "a hit die: {} {}", field(g, "rest"), hp(g));
    inject(&[], &[KeyCode::Escape]);
    frames(g, 1);
    inject(&[], &[]);
    frames(g, 2);
    assert!(field(g, "rest").starts_with("closed"), "{}", field(g, "rest"));
    assert!(g.world.total_hours() - hours < 0.5, "no hour of rest passed");
    // Again: nothing, neither the healing nor the rest.
    let now = hp(g);
    assert_eq!(g.cast_out_of_fight("prayer-of-healing", None, true), Ok(()));
    frames(g, 60);
    assert_eq!((hp(g), field(g, "rest").starts_with("closed")), (now, true), "{}", field(g, "rest"));
}
