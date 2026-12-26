//! What follows a hit, a failed save or a spell by the SRD 5.2.1's wording, second batch: a hold that is torn off (cloaker), a
//! poison that a long rest may end (otyugh), a hit that acts only when it drops its target (phase spider), what an ally's
//! action ends (Sleep, Hypnotic Pattern), the rolling Flaming Sphere, Flesh to Stone's three of a kind, what ends a rage, a
//! Bonus Action gaze, damage on the monster's own turn, only one thing a turn (Abjure Foes), and whom an action takes. The
//! riders and actions tried are the starter library's own.

use rustpg_engine::defs::CharacterDef;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{StatAction, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, goblin_with, hero, log, on_gob, stats};
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_with};

/// The stat block of `id` in the starter library.
pub(crate) fn library(id: &str) -> StatBlock {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/characters.ron");
    let all: Vec<CharacterDef> = ron::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    all.into_iter().find(|c| c.id == id).and_then(|c| c.stats).unwrap_or_else(|| panic!("{id}"))
}

/// The goblin has the hit effects of `id`'s attack `name` on its one attack, which always lands; the rats stay away.
pub(crate) fn hits_like(id: &str, name: &str) -> impl Fn(&mut Project) {
    let on_hit = library(id).attacks.into_iter().find(|a| a.name == name).unwrap().on_hit;
    assert!(!on_hit.is_empty(), "{id} {name}");
    move |p: &mut Project| {
        alone(p);
        stats(p, "goblin", |s| {
            s.initiative = Some(60);
            s.attacks.truncate(1);
            (s.attacks[0].bonus, s.attacks[0].on_hit) = (90, on_hit.clone());
        });
    }
}

/// The goblin has `id`'s action `name` (`change`d), a save that is never made.
fn acts_like(id: &str, name: &str, change: impl Fn(&mut StatAction)) -> impl Fn(&mut Project) {
    let mut a = library(id).actions.into_iter().find(|a| a.name == name).unwrap_or_else(|| panic!("{id} {name}"));
    a.dc = 99;
    change(&mut a);
    move |p: &mut Project| {
        alone(p);
        stats(p, "goblin", |s| (s.initiative, s.actions) = (Some(60), vec![a.clone()]));
    }
}

/// The hero's place in the status's `combat=`: `moved/speed`, the action and Bonus Action left.
fn turn(g: &Game) -> String {
    field(g, "combat").split(['@', ':']).skip(2).take(2).collect::<Vec<_>>().join(":")
}

fn start(name: &str) -> bool {
    crate::common::start(&format!("follow_ups::{name}"), 640, 360, 1.0 / 20.0)
}

#[test]
fn a_blinding_hold_lasts_until_it_is_torn_off_or_its_owner_dies() {
    if !start("a_blinding_hold_lasts_until_it_is_torn_off_or_its_owner_dies") {
        return;
    }
    // A cloaker: blinded turn after turn; its action (a Strength check, as from a grapple) gets the target free.
    let tmp = Scratch::new("follow_cloak");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, hits_like("cloaker", "Attach"));
    let g = &mut game;
    my_turn(g);
    for _ in 0..2 {
        assert_eq!(hero(g), ["blinded"], "{}", log(g));
        next_turn(g);
    }
    g.world.person.abilities.0[0] = 90;
    assert_eq!(g.turn_command("action grapple"), "ok");
    frames(g, 4);
    assert!(hero(g).is_empty(), "torn off: {:?} {}", hero(g), log(g));
    // Dead, it lets go. (It takes half, the hero the rest: `charges_and_rages`.)
    next_turn(g);
    assert_eq!(hero(g), ["blinded"], "{}", log(g));
    g.console_command(r#"heal_character("Gob", -800)"#);
    frames(g, 4);
    next_turn(g);
    assert!(hero(g).is_empty(), "{:?} {}", hero(g), log(g));
    // Only a Large or smaller creature; a darkmantle only one it surprised (advantage on the attack).
    let tmp = Scratch::new("follow_size");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        hits_like("cloaker", "Attach")(p);
        stats(p, "goblin", |s| s.attacks[0].on_hit[0].max_size = Some(rustpg_engine::srd::Size::Small));
    });
    my_turn(&mut game);
    assert!(hero(&game).is_empty(), "too big: {}", log(&mut game));
    let tmp = Scratch::new("follow_mantle");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, hits_like("darkmantle", "Crush"));
    let g = &mut game;
    my_turn(g);
    assert!(log(g).contains("Goblin Archer > ") && hero(g).is_empty(), "no advantage: {}", log(g));
    g.console_command(r#"apply_condition("player", "restrained", 60)"#);
    next_turn(g);
    assert!(hero(g).contains(&"blinded"), "with advantage: {}", log(g));
}

#[test]
fn a_poison_stays_until_a_save_after_a_long_rest() {
    if !start("a_poison_stays_until_a_save_after_a_long_rest") {
        return;
    }
    let tmp = Scratch::new("follow_rest");
    let mut game = room_with(&tmp, "fighter", 5, &[], 1, |p| {
        hits_like("otyugh", "Bite")(p);
        stats(p, "goblin", |s| s.hp = 1);
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["poisoned"], "{}", log(g));
    for who in ["Gob", "RatA", "RatB"] {
        g.console_command(&format!(r#"heal_character("{who}", -400)"#));
        frames(g, 4);
    }
    assert!(until(g, 2000, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    assert_eq!(hero(g), ["poisoned"], "it outlasts the fight");
    for (con, left) in [(-90, true), (90, false)] {
        (g.world.person.abilities.0[2], g.world.person.last_long_rest) = (con, None);
        g.console_command("long_rest()");
        frames(g, 200);
        assert_eq!(hero(g).contains(&"poisoned"), left, "CON {con}: {:?}", hero(g));
    }
}

#[test]
fn a_venom_paralyzes_only_whom_it_drops() {
    if !start("a_venom_paralyzes_only_whom_it_drops") {
        return;
    }
    for (id, name) in [("phase-spider", "Bite"), ("vampire-familiar", "Umbral Dagger")] {
        let tmp = Scratch::new("follow_drop");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, hits_like(id, name));
        let g = &mut game;
        my_turn(g);
        assert!(log(g).contains("Goblin Archer > ") && hero(g).is_empty(), "{id}: a hit that doesn't drop: {:?} {}", hero(g), log(g));
        g.world.hero.hp = Some(1);
        assert_eq!(g.turn_command("end"), "ok");
        assert!(until(g, 2000, |g| g.world.hero.hp == Some(0)), "{id}: {}", log(g));
        assert!(["poisoned", "paralyzed"].iter().all(|c| hero(g).contains(c)), "{id}: {:?} {}", hero(g), log(g));
    }
    // Paralyzed for an hour when the fight is over: the hour passes at once, not in real time.
    let tmp = Scratch::new("follow_numb");
    let mut game = room_with(&tmp, "fighter", 5, &[], 1, |p| {
        hits_like("phase-spider", "Bite")(p);
        stats(p, "goblin", |s| s.attacks[0].on_hit[0].when_dropped = false);
    });
    let g = &mut game;
    assert!(until(g, 2000, |g| hero(g).contains(&"paralyzed")), "{}", log(g));
    let hour = g.world.clock.hour;
    for who in ["Gob", "RatA", "RatB"] {
        g.console_command(&format!(r#"heal_character("{who}", -400)"#));
        frames(g, 4);
    }
    assert!(until(g, 2000, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    frames(g, 4);
    assert!(hero(g).is_empty() && g.world.clock.hour - hour > 0.9, "{:?} at {} after {hour}", hero(g), g.world.clock.hour);
}

#[test]
fn a_sleeper_and_a_spellbound_one_come_to_when_hurt_or_shaken() {
    if !start("a_sleeper_and_a_spellbound_one_come_to_when_hurt_or_shaken") {
        return;
    }
    // (Aimed so that the caster stands outside.)
    for (spell, at, kept) in [("sleep", "5 6", vec!["incapacitated"]), ("hypnotic-pattern", "6 6", vec!["charmed", "incapacitated", "buff:hypnotic-pattern"])] {
        // Hurt: over, in the first stage of Sleep too.
        let tmp = Scratch::new("follow_sleep");
        let mut game = room_with(&tmp, "wizard", 9, &[spell, "magic-missile"], 300, alone);
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} {at}")), "ok");
        frames(g, 6);
        assert!(kept.iter().all(|c| on_gob(g).contains(c)), "{spell}: {} {}", npc_effects(g), log(g));
        g.console_command(r#"heal_character("Gob", -3)"#);
        frames(g, 4);
        assert!(kept.iter().all(|c| !on_gob(g).contains(c)), "{spell}, hurt: {} {}", npc_effects(g), log(g));
        // A thinking ally beside it: its action ends it. (The goblin would sleep on: it fails every save.)
        let tmp = Scratch::new("follow_shake");
        let mut game = room_with(&tmp, "wizard", 9, &[spell], 300, |p| {
            alone(p);
            stats(p, "giant-rat", |s| (s.speed_ft, s.abilities.0[3], s.abilities.0[4]) = (60, 10, 90));
        });
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast {spell} {at}")), "ok");
        frames(g, 6);
        next_turn(g);
        let l = log(g);
        assert!(l.contains("Rat shakes Goblin Archer"), "{spell}: {l}");
        assert!(kept.iter().all(|c| !on_gob(g).contains(c)) && !on_gob(g).contains("unconscious"), "{spell}, shaken: {} {l}", npc_effects(g));
    }
}

#[test]
fn a_flaming_sphere_burns_at_a_turns_end_and_rolls_into_a_foe() {
    if !start("a_flaming_sphere_burns_at_a_turns_end_and_rolls_into_a_foe") {
        return;
    }
    let tmp = Scratch::new("follow_sphere");
    let mut game = room_with(&tmp, "wizard", 5, &["flaming-sphere"], 300, |p| {
        alone(p);
        // (It stays where it is.)
        stats(p, "goblin", |s| (s.speed_ft, s.initiative) = (0, Some(-60)));
    });
    let g = &mut game;
    // (`status`'s combat holds spaces: the fighters are after the first one.)
    let hp = |g: &Game, who: &str| {
        let s = g.status();
        let fight = s.split(" combat=").nth(1).unwrap_or_default();
        fight.split(&format!("{who}:")).nth(1).unwrap_or_default().split('/').next().and_then(|x| x.parse::<i32>().ok()).unwrap_or(-1)
    };
    my_turn(g);
    assert_eq!(g.turn_command("cast flaming-sphere 15 11 slot 2"), "ok");
    assert!(field(g, "areas").ends_with("@15,11"), "{}", field(g, "areas"));
    // Cast again where a creature stands: beside it, nothing burnt yet.
    next_turn(g);
    assert_eq!(g.turn_command("cast flaming-sphere 5 6 slot 2"), "ok");
    frames(g, 6);
    assert!(field(g, "areas").starts_with("flaming-sphere:9:") && field(g, "areas").ends_with("@5,6"), "{}", field(g, "areas"));
    assert_eq!(hp(g, "Gob"), 299, "only where a turn ends: {}", log(g));
    let mine = g.world.hero.hp;
    next_turn(g);
    let burnt = hp(g, "Gob");
    assert!((287..299).contains(&burnt), "{burnt}: {}", log(g));
    // The caster, two tiles away, isn't burnt by it.
    assert!(g.world.hero.hp <= mine && !log(g).contains("Alex: Flaming Sphere, DEX"), "{}", log(g));
    // The Bonus Action rolls it: not through a creature, not farther than 30 feet, not out of a wall.
    assert_eq!(g.turn_command("cast flaming-sphere 15 6 slot 0"), "Out of range");
    assert_eq!(g.turn_command("cast flaming-sphere 5 6 slot 0"), "It is there already");
    let rat = hp(g, "RatA");
    assert_eq!(g.turn_command("cast flaming-sphere 11 6 slot 0"), "ok");
    frames(g, 6);
    assert!(field(g, "areas").ends_with("@10,6"), "it stops in the rat's space: {}", field(g, "areas"));
    assert!(hp(g, "RatA") < rat, "{}", log(g));
    assert!(turn(g).ends_with(":A-"), "the Bonus Action, not the action: {}", turn(g));
    assert_eq!(g.turn_command("cast flaming-sphere 8 6 slot 0"), "Bonus action used");
}

#[test]
fn stone_takes_three_failed_saves_and_no_construct() {
    if !start("stone_takes_three_failed_saves_and_no_construct") {
        return;
    }
    let tmp = Scratch::new("follow_stone");
    let mut game = room_with(&tmp, "wizard", 13, &["flesh-to-stone"], 300, alone);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast flesh-to-stone Gob"), "ok");
    frames(g, 6);
    for k in 0..3 {
        assert!(on_gob(g).contains("restrained") && !on_gob(g).contains("petrified"), "{k}: {} {}", npc_effects(g), log(g));
        next_turn(g);
    }
    assert!(on_gob(g).contains("petrified") && log(g).contains("holds (0 saved, 2 failed)"), "{} {}", npc_effects(g), log(g));
    let tmp = Scratch::new("follow_construct");
    let mut game = room_with(&tmp, "wizard", 13, &["flesh-to-stone"], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| s.creature_type = "construct".into());
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast flesh-to-stone Gob"), "ok");
    frames(g, 6);
    assert!(!on_gob(g).contains("restrained") && on_gob(g).contains("buff:flesh-to-stone"), "{} {}", npc_effects(g), log(g));
}

#[test]
fn a_rage_ends_with_ones_wits_and_in_heavy_armor_and_pays_for_a_presence() {
    if !start("a_rage_ends_with_ones_wits_and_in_heavy_armor_and_pays_for_a_presence") {
        return;
    }
    let tmp = Scratch::new("follow_rage");
    let mut game = room_with(&tmp, "barbarian", 14, &[], 300, alone);
    let g = &mut game;
    g.world.hero.class.as_mut().unwrap().subclass = "berserker".into();
    g.world.person.abilities.0[0] = 20;
    let rages = |g: &Game| field(g, "class_fx").contains("player:rage");
    my_turn(g);
    assert_eq!(g.turn_command("class rage"), "ok");
    assert!(rages(g), "{}", field(g, "class_fx"));
    g.console_command(r#"apply_condition("player", "incapacitated", 6)"#);
    frames(g, 4);
    assert!(!rages(g), "incapacitated: {}", field(g, "class_fx"));
    next_turn(g);
    next_turn(g);
    assert_eq!(g.turn_command("class rage"), "ok");
    // (Putting on armor takes minutes, no turn of a fight: an event does it.)
    *g.world.hero.equipment.slot_mut(rustpg_engine::defs::EquipSlot::Body) = Some(rustpg_engine::inventory::ItemStack::new("chainmail", 1));
    frames(g, 4);
    assert!(!rages(g), "in heavy armor: {} {}", field(g, "class_fx"), field(g, "equip"));
    next_turn(g);
    assert_eq!(g.turn_command("class rage"), "Not in heavy armor");
    // Intimidating Presence once a long rest, then with a use of Rage each time.
    let spent = |g: &Game| g.world.hero.spent.iter().map(|(k, v)| (k.clone(), *v)).collect::<std::collections::BTreeMap<_, _>>();
    let used = |g: &Game, id: &str| spent(g).get(id).copied().unwrap_or(0);
    let rage = used(g, "rage");
    for k in 0..2 {
        assert_eq!(g.turn_command("class intimidating-presence Gob"), "ok", "{k}: {:?}", spent(g));
        assert_eq!((used(g, "intimidating-presence"), used(g, "rage")), (1, rage + k), "{:?}", spent(g));
        next_turn(g);
    }
}

#[test]
fn a_gaze_takes_the_bonus_action_and_turns_to_stone() {
    if !start("a_gaze_takes_the_bonus_action_and_turns_to_stone") {
        return;
    }
    for id in ["basilisk", "medusa"] {
        let tmp = Scratch::new("follow_gaze");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, acts_like(id, "Petrifying Gaze", |_| {}));
        let g = &mut game;
        my_turn(g);
        assert_eq!(hero(g), ["restrained"], "{id}: {}", log(g));
        let l = log(g);
        assert!(l.contains("Petrifying Gaze") && l.contains("Goblin Archer > "), "{id}: its gaze and its attack in one turn: {l}");
        assert_eq!(g.turn_command("end"), "ok");
        assert_eq!(hero(g), ["petrified"], "{id}: {}", log(g));
    }
}

#[test]
fn a_hold_hurts_as_the_monsters_turn_begins() {
    if !start("a_hold_hurts_as_the_monsters_turn_begins") {
        return;
    }
    for (id, name) in [("water-elemental", "Whelm"), ("invisible-stalker", "Vortex"), ("gelatinous-cube", "Engulf")] {
        let tmp = Scratch::new("follow_hold");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            acts_like(id, name, |a| (a.per_day, a.recharge) = (1, 0))(p);
            stats(p, "goblin", |s| s.attacks[0].bonus = -90);
            stats(p, "giant-rat", |s| s.attacks[0].bonus = -90);
        });
        let g = &mut game;
        my_turn(g);
        let hp = g.world.hero.hp.unwrap();
        assert!(hp < 1000 && !hero(g).is_empty(), "{id}: {} {}", hp, log(g));
        assert!(!log(g).contains(&format!("Alex: {name} ")), "{id}: nothing as its own turn begins: {}", log(g));
        next_turn(g);
        assert!(g.world.hero.hp.unwrap() < hp, "{id}: on the monster's turn: {}", log(g));
    }
    // A salamander's coils: bludgeoning and fire, one hit of the sum.
    let tmp = Scratch::new("follow_coils");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, acts_like("salamander", "Constrict", |a| a.per_day = 1));
    let g = &mut game;
    my_turn(g);
    assert!(log(g).matches("Alex: STR ").count() == 1 && hero(g) == ["grappled", "restrained"], "{:?} {}", hero(g), log(g));
}

#[test]
fn one_thing_a_turn_is_a_move_or_an_action_or_a_bonus_action() {
    if !start("one_thing_a_turn_is_a_move_or_an_action_or_a_bonus_action") {
        return;
    }
    let tmp = Scratch::new("follow_one");
    let mut game = room_with(&tmp, "barbarian", 5, &[], 300, goblin_with("condition: Some(Frightened), rounds: 10, per_day: 1, after: (buff: Some(OneThing))"));
    let g = &mut game;
    my_turn(g);
    assert_eq!(turn(g).split(':').nth(1), Some("AB"), "{}", turn(g));
    // Moved: neither of the others.
    assert_eq!(g.turn_command("move 2 6"), "ok");
    frames(g, 30);
    assert_eq!(turn(g).split(':').nth(1), Some("--"), "{} {}", turn(g), log(g));
    assert_ne!(g.turn_command("class rage"), "ok");
    next_turn(g);
    // Its action: both attacks of it, but no step and no Bonus Action.
    assert_eq!(g.turn_command("action dodge"), "ok");
    assert_ne!(g.turn_command("move 1 6"), "ok");
    assert_ne!(g.turn_command("class rage"), "ok");
    next_turn(g);
    // Its Bonus Action: no action, no step.
    assert_eq!(g.turn_command("class rage"), "ok");
    assert_ne!(g.turn_command("move 1 6"), "ok");
    assert_ne!(g.turn_command("action dodge"), "ok");
    // The paladin's oath gives it.
    let tmp = Scratch::new("follow_oath");
    let mut game = room_with(&tmp, "paladin", 9, &[], 300, alone);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("class abjure-foes Gob"), "ok");
    frames(g, 4);
    assert!(on_gob(g).contains("frightened") && on_gob(g).contains("buff:act:Abjure Foes"), "{}", npc_effects(g));
}

#[test]
fn an_action_takes_only_whom_it_holds_and_who_is_small_enough() {
    if !start("an_action_takes_only_whom_it_holds_and_who_is_small_enough") {
        return;
    }
    // A chuul's tentacles: not one it doesn't grapple.
    let tmp = Scratch::new("follow_chuul");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, acts_like("chuul", "Paralyzing Tentacles", |_| {}));
    let g = &mut game;
    my_turn(g);
    assert!(hero(g).is_empty() && !log(g).contains("Paralyzing"), "{}", log(g));
    let tmp = Scratch::new("follow_chuul2");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        acts_like("chuul", "Paralyzing Tentacles", |_| {})(p);
        let pincer = library("chuul").attacks[0].on_hit.clone();
        stats(p, "goblin", |s| (s.attacks[0].bonus, s.attacks[0].on_hit) = (90, pincer.clone()));
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["grappled"], "{}", log(g));
    assert_eq!(g.turn_command("end"), "ok");
    assert!(until(g, 4000, |g| hero(g).contains(&"paralyzed")), "{:?} {}", hero(g), log(g));
    // Constrict: none that is too big.
    for (size, held) in [(rustpg_engine::srd::Size::Small, false), (rustpg_engine::srd::Size::Large, true)] {
        let tmp = Scratch::new("follow_constrict");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, acts_like("behir", "Constrict", |a| a.max_size = Some(size)));
        let g = &mut game;
        my_turn(g);
        assert_eq!(hero(g).contains(&"grappled"), held, "{size:?}: {}", log(g));
    }
}
