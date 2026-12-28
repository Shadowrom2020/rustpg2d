//! Fights left to the AI from the first turn to the last (`runtime/turns/ai.rs`, `ai_cast.rs`, `monster_actions.rs`): the
//! hero and a companion against monsters of the test's own whose stat blocks have what the SRD's have: a breath that
//! recharges, legendary actions, a spell list, a bite that knocks down, a regeneration only fire stops. Read from
//! `monster_fx=`, `areas=`, the conditions and the fight's log.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::{Behavior, CharacterDef, EquipSlot};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::{Area, Shape};
use rustpg_engine::srd::statblock::{HitRider, Regeneration, StatAction, StatAttack, StatBlock, StatLegendary, StatSpell, StatSpellcasting};
use rustpg_engine::srd::{Abilities, Ability, Condition, DamageType};

use crate::common::{field, frames, Scratch};
use crate::testroom::{self, list, put, run, FRIEND};

/// A monster of the test's own: the guard's body, the stat block `s`.
fn monster(p: &mut Project, id: &str, name: &str, s: StatBlock) {
    let mut c: CharacterDef = p.db.character(testroom::FOE).expect("the room's foe").clone();
    (c.id, c.name) = (id.into(), name.into());
    c.behavior = Behavior::chase(20.0);
    c.stats = Some(s);
    p.db.characters.push(c);
}

fn bite(name: &str, dice: &str, on_hit: Vec<HitRider>) -> StatAttack {
    StatAttack { name: name.into(), bonus: 8, dice: dice.into(), damage_type: Some(DamageType::Piercing), reach_ft: 5, on_hit, ..Default::default() }
}

/// What the fight showed, each value of a field once, in the order seen.
#[derive(Default)]
struct Seen {
    fx: Vec<String>,
    areas: Vec<String>,
    effects: Vec<String>,
    /// The fight's whole log (the game keeps only its last lines).
    log: Vec<String>,
}

impl Seen {
    /// What the fight shows now.
    fn look(&mut self, game: &mut Game) {
        for (v, s) in [(&mut self.fx, field(game, "monster_fx")), (&mut self.areas, field(game, "areas")), (&mut self.effects, list(game, "effects").join(" "))] {
            if v.last() != Some(&s) {
                v.push(s);
            }
        }
        if field(game, "combat") != "off" {
            let now: Vec<String> = game.turn_command("log 1000").split(" | ").map(Into::into).collect();
            let known = (0..=now.len().min(self.log.len())).rev().find(|k| self.log.ends_with(&now[..*k])).unwrap_or(0);
            self.log.extend_from_slice(&now[known..]);
        }
    }

    /// How many lines of the log hold `what`.
    fn said(&self, what: &str) -> usize {
        self.log.iter().filter(|l| l.contains(what)).count()
    }
}

/// The fight goes on by itself until `done` (at most `n` frames).
fn watch(game: &mut Game, seen: &mut Seen, n: usize, done: impl Fn(&Game, &Seen) -> bool) {
    for _ in 0..n {
        frames(game, 1);
        seen.look(game);
        if done(game, seen) {
            return;
        }
    }
    panic!("the fight never came to that: {:#?}", seen.log);
}

fn over(game: &Game, _: &Seen) -> bool {
    field(game, "combat") == "off"
}

#[test]
fn a_breath_recharges_and_a_witch_casts_while_the_ai_fights_for_everyone() {
    if !crate::common::start("fight_by_ai::a_breath_recharges_and_a_witch_casts_while_the_ai_fights_for_everyone", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_by_ai");
    let mut game = testroom::open(
        &tmp,
        "lair",
        20,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Anna", 5, 6);
            put(m, EntityKind::Character, "t_drake", "Drake", 9, 6);
            put(m, EntityKind::Character, "t_witch", "Witch", 13, 4);
        },
        |p| {
            let breath = StatAction { name: "Fire Breath".into(), area: Some(Area { shape: Shape::Cone, feet: 30, width: 0 }), save: Ability::Dex, dc: 13, dice: "4d6".into(), damage_type: Some(DamageType::Fire), half: true, recharge: 4, ..Default::default() };
            let prone = HitRider { save: Some(Ability::Str), dc: 30, condition: Some(Condition::Prone), ..Default::default() };
            monster(
                p,
                "t_drake",
                "Drake",
                StatBlock {
                    abilities: Abilities([18, 10, 16, 6, 10, 8]),
                    ac: 12,
                    hp: 90,
                    attacks: vec![bite("Bite", "1d10+4", vec![prone])],
                    actions: vec![breath],
                    legendary: vec![StatLegendary { name: "Snap".into(), attack: "Bite".into(), cost: 1, ..Default::default() }],
                    legendary_points: 2,
                    legendary_resistance: 1,
                    ..Default::default()
                },
            );
            let spell = |id: &str, level| StatSpell { spell: id.into(), level, ..Default::default() };
            monster(
                p,
                "t_witch",
                "Witch",
                StatBlock {
                    abilities: Abilities([8, 14, 12, 16, 12, 10]),
                    ac: 12,
                    hp: 40,
                    attacks: vec![bite("Claw", "1d4", vec![])],
                    spellcasting: Some(StatSpellcasting { level: 5, ability: Ability::Int, dc: 14, attack: 6, slots: vec![2, 1], spells: vec![spell("fire-bolt", 0), spell("magic-missile", 1), spell("moonbeam", 2)] }),
                    ..Default::default()
                },
            );
        },
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    g.world.person.abilities = Abilities([18, 10, 14, 10, 10, 10]);
    *g.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
    testroom::hit_points(g, 2000, 2000);
    run(g, r#"follow("Anna")"#, 5);
    g.turn_command("fast on");
    g.turn_command("start");
    g.turn_command("ai player on");
    g.turn_command("ai Anna on");
    let mut seen = Seen::default();
    watch(g, &mut seen, 6000, over);
    // (The breath: used, charged again by its roll, used again; the legendary points: spent on others' turns, back on its own.)
    let breaths = seen.said("Drake: Fire Breath");
    let charged = seen.fx.iter().position(|f| f.contains("spent(Fire_Breath)")).is_some_and(|k| seen.fx[k..].iter().any(|f| f.starts_with("Drake:legendary")));
    assert!(breaths >= 2 && charged, "{breaths} breaths: {:?}", seen.fx);
    assert!(seen.log.iter().any(|l| l.contains(": DEX") && l.contains("failed")) && seen.log.iter().any(|l| l.contains(": DEX") && l.contains("saved")), "{:#?}", seen.log);
    let points = |n: i32| seen.fx.iter().filter(|f| f.contains(&format!(":legendary{n}:"))).count();
    assert!(points(2) >= 2 && points(1) >= 1 && points(0) >= 1, "{:?}", seen.fx);
    assert!(seen.said("Drake: Snap (legendary action)") >= 3, "{:#?}", seen.log);
    // (The witch's best first: her one lasting area on the two who stand together, moved after them when they walk out of it, and it
    // runs out; then her bolts.)
    assert_eq!(seen.areas[..2], ["-".to_string(), "moonbeam:5:60s@4,6".into()], "{:?}", seen.areas);
    assert!(seen.areas.iter().skip(2).any(|a| a.starts_with("moonbeam:5:") && !a.contains(":60s")) && seen.areas.last().is_some_and(|a| a == "-"), "{:?}", seen.areas);
    assert_eq!(seen.said("Witch: Moonbeam (slot 2)"), 1, "one slot of the second level: {:#?}", seen.log);
    assert_eq!(seen.said("Witch: Magic Missile"), 2, "two of the first: {:#?}", seen.log);
    assert!(seen.said("Witch: Fire Bolt") > 0 || seen.said("Witch >") > 0, "{:#?}", seen.log);
    // (The bite throws the hero down, who gets up on the next turn.)
    assert!(seen.said("/30 failed, Prone") > 0 && seen.effects.iter().any(|e| e.contains("prone")) && seen.effects.iter().filter(|e| e.is_empty()).count() >= 2, "{:?}", seen.effects);
    // (Won: the monsters are dead, both of the party stand and paid for it.)
    assert_eq!((g.named_entity_tile("Drake"), g.named_entity_tile("Witch")), (None, None));
    let hp = |f: String| f.trim_start_matches("Some(").trim_end_matches(')').parse::<i32>().unwrap_or(-1);
    let hero = hp(field(g, "hp"));
    assert!((1..2000).contains(&hero), "{hero}");
    assert!(field(g, "companions").starts_with(r#"["Anna:4"#), "{}", field(g, "companions"));
}

#[test]
fn a_regenerating_beast_gets_up_until_fire_stops_it() {
    if !crate::common::start("fight_by_ai::a_regenerating_beast_gets_up_until_fire_stops_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_regenerate");
    let mut game = testroom::open(
        &tmp,
        "swamp",
        20,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, "t_torch", "Torch", 14, 6);
            put(m, EntityKind::Character, "t_troll", "Troll", 6, 6);
        },
        |p| {
            let claw = StatBlock { abilities: Abilities([14, 8, 16, 6, 8, 6]), ac: 5, hp: 12, attacks: vec![bite("Claw", "1d4", vec![])], ..Default::default() };
            monster(p, "t_troll", "Troll", StatBlock { regeneration: Some(Regeneration { hp: 10, stopped_by: vec![DamageType::Fire], revives: true }), ..claw.clone() });
            // (The friend who carries the fire, held back until the sword has shown that it does not end this.)
            let brand = StatAttack { damage_type: Some(DamageType::Fire), ..bite("Brand", "2d6+6", vec![]) };
            let mut c = p.db.character(FRIEND).expect("the room's friend").clone();
            (c.id, c.name) = ("t_torch".into(), "Torch".into());
            c.stats = Some(StatBlock { hp: 500, attacks: vec![brand], ..claw });
            p.db.characters.push(c);
        },
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    g.world.person.abilities = Abilities([18, 10, 14, 10, 10, 10]);
    *g.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
    testroom::hit_points(g, 500, 500);
    run(g, r#"follow("Torch"); order("Torch", "passive")"#, 5);
    g.turn_command("fast on");
    g.turn_command("start");
    g.turn_command("ai player on");
    g.turn_command("ai Torch on");
    let mut seen = Seen::default();
    watch(g, &mut seen, 4000, |_, s| s.said("Troll regenerates and gets up") == 3);
    assert!(seen.fx.iter().any(|f| f == "Troll:regen:down") && !seen.fx.iter().any(|f| f.contains("stopped")), "{:?}", seen.fx);
    assert!(seen.said("Troll falls, still twitching") >= 3, "{:#?}", seen.log);
    // (Told to fight: one blow of the brand and it lies for good.)
    run(g, r#"order("Torch", "attack")"#, 2);
    watch(g, &mut seen, 4000, over);
    assert!(seen.fx.iter().any(|f| f == "Troll:regen:stopped" || f == "Troll:regen:down:stopped"), "{:?}", seen.fx);
    assert_eq!(g.named_entity_tile("Troll"), None);
}

/// `id`'s class: `class` of `level` with `subclass` and the spells `picks` names.
fn of_class(p: &mut Project, id: &str, class: &str, subclass: &str, level: u32, picks: &[(&str, &[&str])]) {
    let i = p.db.characters.iter().position(|c| c.id == id).expect("a character of the test's own");
    let c = &mut p.db.characters[i];
    c.class = Some(HeroClass { class: class.into(), subclass: subclass.into(), picks: picks.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect(), ..Default::default() });
    c.level = level;
}

#[test]
fn a_bandit_rogue_dashes_strikes_from_behind_and_runs_by_its_class() {
    if !crate::common::start("fight_by_ai::a_bandit_rogue_dashes_strikes_from_behind_and_runs_by_its_class", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_rogue");
    let mut game = testroom::open(
        &tmp,
        "alley",
        30,
        (4, 6),
        |m| {
            // (The brute beside the hero gives the rogue its Sneak Attack; the plain bandit is as far away and has no class.)
            put(m, EntityKind::Character, "t_brute", "Brute", 5, 6);
            put(m, EntityKind::Character, "t_rogue", "Rogue", 15, 7);
            put(m, EntityKind::Character, "t_plain", "Plain", 15, 4);
        },
        |p| {
            let dagger = StatAttack { bonus: 20, ..bite("Dagger", "1d4", vec![]) };
            let thug = StatBlock { abilities: Abilities([10, 16, 12, 10, 10, 10]), ac: 5, hp: 60, speed_ft: 30, attacks: vec![dagger], ..Default::default() };
            monster(p, "t_plain", "Plain", thug.clone());
            monster(p, "t_rogue", "Rogue", thug.clone());
            monster(p, "t_brute", "Brute", StatBlock { abilities: Abilities([16, 10, 14, 8, 8, 8]), hp: 500, ..thug });
            of_class(p, "t_rogue", "rogue", "thief", 5, &[]);
            of_class(p, "t_brute", "barbarian", "berserker", 5, &[]);
            for id in ["t_rogue", "t_plain"] {
                let c = p.db.characters.iter_mut().find(|c| c.id == id).unwrap();
                // (A finesse weapon in the hand: what Sneak Attack asks for.)
                *c.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("dagger", 1));
            c.behavior = Behavior::Chase { sight: 20.0, leash: 0.0, flee_below: 0.5, keep_distance: 0.0, group: true, alert: 20.0 };
            }
        },
    );
    let g = &mut game;
    g.world.person.abilities = Abilities([18, 10, 14, 10, 10, 10]);
    testroom::hit_points(g, 5000, 5000);
    g.turn_command("fast on");
    g.turn_command("start");
    g.turn_command("ai player on");
    let mut seen = Seen::default();
    watch(g, &mut seen, 3000, |_, s| s.said("Rogue: sneak attack") >= 2);
    // (Eleven tiles at 30 ft a turn: only with the bonus action's Dash too is it there in the first round, its action left to strike.)
    let at = |what: &str| seen.log.iter().position(|l| l.contains(what)).unwrap_or(usize::MAX);
    assert!(at("Rogue: Cunning Action: Dash") < at("Rogue: sneak attack") && at("Rogue: sneak attack") < at("Plain > "), "{:#?}", seen.log);
    assert!(seen.log.iter().any(|l| l.starts_with("Rogue: sneak attack +")) && seen.said("Plain: sneak attack") == 0 && seen.said("Plain: Cunning") == 0, "{:#?}", seen.log);
    // (The brute rages and strikes twice, its class's Extra Attack; its uses are its own, counted for this fight.)
    assert_eq!(seen.said("Brute: Rage"), 1, "{:#?}", seen.log);
    assert!(seen.log.windows(2).any(|w| w.iter().all(|l| l.starts_with("Brute > "))), "{:#?}", seen.log);
    // Badly hurt it is off: past whoever stands beside it with its bonus action, and as far as its action carries it.
    run(g, r#"heal_character("Rogue", -45)"#, 1);
    watch(g, &mut seen, 3000, |_, s| s.said("Rogue got away") == 1);
    let (off, flees) = (seen.log.iter().rposition(|l| l.contains("Rogue: Cunning Action: Disengage")), seen.log.iter().position(|l| l.contains("Rogue: flees")));
    assert!(off.is_some() && off < flees, "{:#?}", seen.log);
}

#[test]
fn a_hostile_cleric_turns_the_dead_heals_and_casts_by_its_class() {
    if !crate::common::start("fight_by_ai::a_hostile_cleric_turns_the_dead_heals_and_casts_by_its_class", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_cleric");
    let mut game = testroom::open(
        &tmp,
        "crypt",
        24,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, "t_bones", "Bones", 5, 5);
            put(m, EntityKind::Character, "t_cleric", "Cleric", 9, 6);
            put(m, EntityKind::Character, "t_thug", "Thug", 6, 7);
        },
        |p| {
            let mace = StatAttack { damage_type: Some(DamageType::Bludgeoning), ..bite("Mace", "1d6", vec![]) };
            monster(p, "t_cleric", "Cleric", StatBlock { abilities: Abilities([10, 10, 14, 10, 30, 10]), ac: 25, hp: 300, attacks: vec![mace.clone()], ..Default::default() });
            monster(p, "t_thug", "Thug", StatBlock { abilities: Abilities([12, 10, 14, 10, 10, 10]), ac: 5, hp: 90, attacks: vec![mace.clone()], ..Default::default() });
            of_class(p, "t_cleric", "cleric", "life", 3, &[("cantrips", &["sacred-flame"]), ("spells", &["cure-wounds", "guiding-bolt", "fireball"])]);
            // (The party's own dead: a skeleton that follows the hero.)
            let mut c = p.db.character(FRIEND).expect("the room's friend").clone();
            (c.id, c.name) = ("t_bones".into(), "Bones".into());
            c.stats = Some(StatBlock { creature_type: "Undead".into(), abilities: Abilities([10, 10, 10, 6, 1, 5]), ac: 10, hp: 500, attacks: vec![mace], ..Default::default() });
            p.db.characters.push(c);
        },
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    g.world.person.abilities = Abilities([18, 10, 14, 10, 10, 10]);
    *g.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
    testroom::hit_points(g, 5000, 5000);
    run(g, r#"follow("Bones")"#, 5);
    g.turn_command("fast on");
    g.turn_command("start");
    g.turn_command("ai player on");
    g.turn_command("ai Bones on");
    let mut seen = Seen::default();
    watch(g, &mut seen, 3000, |_, s| s.said("Cleric: Turn Undead (DC 20)") == 1);
    // (8 + its proficiency at level 3 + Wisdom 30's 10: DC 20, which bones of Wisdom 1 can't make but by a natural 20's 15.)
    assert!(seen.log.iter().any(|l| l.starts_with("Bones: WIS") && l.contains("/20 failed")), "{:#?}", seen.log);
    // Its friend badly hurt: healed, by Preserve Life or Divine Spark (what is left of its Channel Divinity) or a spell; then its spells.
    run(g, r#"heal_character("Thug", -70)"#, 1);
    watch(g, &mut seen, 3000, |_, s| s.log.iter().any(|l| l.starts_with("Cleric: ") && (l.contains("Preserve Life +") || (l.contains("> Thug +") && !l.contains("DC")))));
    watch(g, &mut seen, 6000, |_, s| s.said("Cleric: Guiding Bolt") + s.said("Cleric: Sacred Flame") >= 6);
    // (Two uses of Channel Divinity at level 3 and no more, whatever they went into.)
    let channeled = ["Cleric: Turn Undead", "Cleric: Preserve Life", "Cleric: Divine Spark"].iter().map(|w| seen.said(w)).sum::<usize>();
    assert_eq!(channeled, 2, "{:#?}", seen.log);
    // (Four slots of the first level and two of the second; a spell its class can't have at this level isn't its.)
    let slotted = seen.log.iter().filter(|l| l.starts_with("Cleric: ") && l.contains("(slot ")).count();
    assert!((1..=6).contains(&slotted) && seen.said("Cleric: Fireball") == 0, "{:#?}", seen.log);
}
