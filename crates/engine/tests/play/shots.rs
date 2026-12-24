//! Arrows fly in a straight line from the shooter's hand to the target's chest (`shots=`): the hero
//! on the harbour's fishing pier (its deck 12 px over the water) shoots with a bow at a foe on the quay; the
//! shot leaves the hero at the height of a hand over the deck and ends at the foe's chest over the
//! quay when it hits, past it (by its shoulder, on over the ground) when it misses.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A shot of `shots=`: where it started and where it ends (tiles over the ground, the height in world pixels).
#[derive(Debug)]
struct Shot {
    from: (f32, f32, f32),
    to: (f32, f32, f32),
}

/// The first shot `shots=` lists.
fn first_shot(game: &Game) -> Option<Shot> {
    let s = field(game, "shots");
    let one = s.strip_prefix('[')?.split(' ').next()?;
    let (_, rest) = one.split_once(':')?;
    let (from, rest) = rest.split_once('>')?;
    let (to, _) = rest.split_once('@')?;
    let point = |p: &str| -> Option<(f32, f32, f32)> {
        let (xy, h) = p.split_once('+')?;
        let (x, y) = xy.split_once(',')?;
        Some((x.parse().ok()?, y.parse().ok()?, h.parse().ok()?))
    };
    Some(Shot { from: point(from)?, to: point(to)? })
}

/// A game on a scratch copy of the example: a foe (the example's guard, staying where it stands) on
/// the harbour at tile `foe`, the hero at tile `hero` with a bow and arrows in hand, at noon.
fn harbour_with_a_foe(scratch: &str, hero: (i32, i32), foe: (i32, i32)) -> (Scratch, Game) {
    harbour_with(scratch, hero, foe, false)
}

/// [`harbour_with_a_foe`], the foe a mage (the SRD's, its spells made a wizard's) when `mage`: it knows Fire Bolt and Shield, nothing else.
fn harbour_with(scratch: &str, hero: (i32, i32), foe: (i32, i32), mage: bool) -> (Scratch, Game) {
    let tmp = Scratch::new(scratch);
    let root = tmp.join("proj");
    example_copy(&root);
    let path = root.join("maps/harbour.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the harbour loads");
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "shot_foe", foe.0 as f32 * 32.0 + 16.0, foe.1 as f32 * 32.0 + 31.0);
    e.name = "Foe".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &path).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (hero.0 as f32 * 32.0 + 16.0, hero.1 as f32 * 32.0 + 16.0);
    let text = format!("(version: 4, flags: [], vars: {{}}, entities: {{}}, fired: [], current_map: \"harbour\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Left, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The example's guard as a foe that stays where it is.)
    let mut def = project.db.character("guard").expect("the example's guard").clone();
    (def.id, def.name, def.hostile, def.faction) = ("shot_foe".into(), "Foe".into(), true, "monsters".into());
    def.triggers.clear();
    if mage {
        use rustpg_engine::srd::{Ability, StatSpell, StatSpellcasting};
        // (SRD 5.2.1's mage shoots Arcane Bursts and casts its spells innately: this one is the wizard of the test,
        // Fire Bolt from a 9th-level caster's slots and Shield, nothing else, without its mage armor: the seeds below were found for AC 12.)
        let mut block = rustpg_engine::srd::npc_template("mage").expect("the SRD's mage").clone();
        (block.hp, block.ac, block.attacks, block.multiattack, block.actions) = (60, 12, Vec::new(), 0, Vec::new());
        let spell = |id: &str, level| StatSpell { spell: id.into(), level, ..Default::default() };
        block.spellcasting = Some(StatSpellcasting { level: 9, ability: Ability::Int, dc: 14, attack: 6, slots: vec![4, 3, 3, 3, 1], spells: vec![spell("fire-bolt", 0), spell("shield", 1)] });
        (def.stats, def.combatant) = (Some(block), true);
    }
    project.db.characters.push(def);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "harbour" && !g.fading()), "the harbour: {}", game.status());
    game.console_command("give_item(\"bow\", 1)");
    game.console_command("give_item(\"arrows\", 20)");
    assert!(game.item_command("equip", "bow").contains("ok"), "the bow in the hands");
    (tmp, game)
}

/// Plays the fight on until it is the hero's turn with no arrow in the air (true), the foe's turns as the dice fall.
fn until_the_heros_turn(game: &mut Game) -> bool {
    if field(game, "combat") == "off" {
        game.console_command("start_combat()");
    }
    until(game, 1200, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "shots") == "-")
}

#[test]
fn an_arrow_from_the_pier_flies_from_the_hand_to_the_chest_of_a_foe_on_the_quay() {
    if !crate::common::start("shots::an_arrow_from_the_pier_flies_from_the_hand_to_the_chest_of_a_foe_on_the_quay", 640, 360, 1.0 / 30.0) {
        return;
    }
    // A foe on the Long Quay north of the fishing pier (its deck: columns 26 and 27, rows 59..65), the hero out on the deck.
    let (_tmp, mut game) = harbour_with_a_foe("shots", (26, 62), (26, 54));
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    assert_eq!(field(&game, "deck").split('/').next(), Some("12.0"), "the hero stands on the deck");
    frames(&mut game, 5);
    // The foe's shots at the hero (its turns first, as the dice fall) end at the hero's chest over the deck, or past.
    let mut foe_shots = 0;
    // Two shots: the dice say hit or miss (the fight's log tells which).
    for seed in [3, 11] {
        rustpg_engine::srd::dice::seed(seed);
        if field(&game, "combat") == "off" {
            game.console_command("start_combat()");
        }
        for _ in 0..1200 {
            if field(&game, "combat").split(':').nth(1) == Some("player") && field(&game, "shots") == "-" {
                break;
            }
            if let Some(shot) = first_shot(&game).filter(|s| s.from.1 < 58.0) {
                // From the quay (its ground, no deck) at the hero: its hand at a hand's height over the quay.
                assert!((8.0..=34.0).contains(&shot.from.2), "the foe's hand: {shot:?}");
                let at_hero = (shot.to.0 - 26.5).abs() < 0.4 && (shot.to.1 - 62.97).abs() < 0.4;
                assert!(!at_hero || (12.0 + 14.0..=12.0 + 34.0).contains(&shot.to.2), "at the hero's chest over the deck: {shot:?}");
                assert!(at_hero || shot.to.1 > 63.5, "or past the hero: {shot:?}");
                foe_shots += 1;
                assert!(until(&mut game, 300, |g| field(g, "shots") == "-"), "the foe's arrow is gone");
            }
            frames(&mut game, 1);
        }
        assert!(field(&game, "combat").split(':').nth(1) == Some("player"), "the hero's turn: {}", field(&game, "combat"));
        frames(&mut game, 5);
        let said = game.turn_command("attack Foe");
        assert!(said.contains("ok"), "the hero shoots: {said}");
        assert!(until(&mut game, 60, |g| first_shot(g).is_some()), "an arrow flies: shots={}", field(&game, "shots"));
        let shot = first_shot(&game).unwrap();
        let log = game.turn_command("log 3");
        let hit = !log.contains(": miss");
        eprintln!("[shots] the hero's shot (hit: {hit}): {shot:?}");
        // From the hero's hand: by the hero, over the deck at about the waist or the chest.
        let (fx, fy, fh) = shot.from;
        // (In a fight the feet stand at the tile's front: 26.5, 62.97.)
        assert!((fx - 26.5).abs() < 0.4 && (fy - 62.97).abs() < 0.4, "it leaves the hero (26.5, 63.0): {shot:?}");
        assert!((12.0 + 10.0..=12.0 + 34.0).contains(&fh), "at a hand's height over the deck (12 px): {shot:?}");
        let (tx, ty, th) = shot.to;
        if hit {
            // At the foe's chest, over the quay's ground.
            assert!((tx - 26.5).abs() < 0.5 && (ty - 54.97).abs() < 0.5, "it ends at the foe (26.5, 55.0): {shot:?} {log}");
            assert!((14.0..=34.0).contains(&th), "at its chest: {shot:?}");
        } else {
            // Past the foe, further north.
            assert!(ty < 54.97 - 1.0, "it flies on past the foe: {shot:?} {log}");
        }
        assert!(until(&mut game, 300, |g| field(g, "shots") == "-"), "the arrow is gone: shots={}", field(&game, "shots"));
        let _ = game.turn_command("end");
    }
    eprintln!("[shots] the foe shot {foe_shots} times");
}

/// A click on a foe out of reach (or `turn attack`) with a bow walks to the nearest tile that sees it, not up to the
/// foe: from the harbour's (88,47) the fish stall (91,47) hides a foe at (94,47); the hero walked round to (93,47),
/// next to it, and shot at disadvantage.
#[test]
fn a_bow_walks_round_the_stall_not_up_to_the_foe() {
    if !crate::common::start("shots::a_bow_walks_round_the_stall_not_up_to_the_foe", 640, 360, 1.0 / 30.0) {
        return;
    }
    let (_tmp, mut game) = harbour_with_a_foe("shots_stall", (88, 47), (94, 47));
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    frames(&mut game, 5);
    rustpg_engine::srd::dice::seed(3);
    assert!(until_the_heros_turn(&mut game), "the hero's turn: {}", field(&game, "combat"));
    let said = game.turn_command("attack Foe");
    assert!(said.contains("ok"), "the hero attacks: {said}");
    assert!(until(&mut game, 300, |g| first_shot(g).is_some()), "an arrow flies: shots={}", field(&game, "shots"));
    let tile = field(&game, "tile");
    let (x, y) = tile.trim_matches(|c| c == '(' || c == ')').split_once(',').map(|(x, y)| (x.parse::<i32>().unwrap(), y.parse::<i32>().unwrap())).unwrap();
    assert!((x - 94).abs().max((y - 47).abs()) > 1, "the hero shoots from afar, not from next to the foe: {tile}");
    assert!((x - 88).abs().max((y - 47).abs()) <= 2, "a step or two from where it stood: {tile}");
    let shot = first_shot(&game).unwrap();
    assert!((shot.from.0 - (x as f32 + 0.5)).abs() < 0.6, "from the hero: {shot:?}");
}

/// A shot that a reaction turns into a miss after it left the bow (the foe's Shield) flies past the foe as a miss
/// does, not on to its chest.
#[test]
fn a_shot_turned_by_shield_flies_past() {
    if !crate::common::start("shots::a_shot_turned_by_shield_flies_past", 640, 360, 1.0 / 30.0) {
        return;
    }
    let (_tmp, mut game) = harbour_with("shots_shield", (12, 55), (18, 52), true);
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    frames(&mut game, 5);
    // (The fight's start, its initiative and the mage's first turns, from fixed dice too: a test thread's dice start
    // from the clock, and a start where the mage's Fire Bolts felled the hero first ended the fight before the hero's turn.)
    rustpg_engine::srd::dice::seed(1);
    // (The dice until the hero's shot hits and the mage's Shield turns it: a seed that does.)
    let mut shielded = false;
    for seed in 1..40 {
        assert!(until_the_heros_turn(&mut game), "the hero's turn: {}", field(&game, "combat"));
        rustpg_engine::srd::dice::seed(seed);
        let said = game.turn_command("attack Foe");
        assert!(said.contains("ok"), "the hero shoots: {said}");
        assert!(until(&mut game, 60, |g| first_shot(g).is_some()), "an arrow flies: shots={}", field(&game, "shots"));
        let shot = first_shot(&game).unwrap();
        let log = game.turn_command("log 2");
        let at_chest = (shot.to.0 - 18.5).abs() < 0.5 && (shot.to.1 - 52.97).abs() < 0.5;
        if log.contains("Shield") {
            assert!(!at_chest, "turned by Shield, it flies past: {shot:?} {log}");
            shielded = true;
            break;
        }
        assert_eq!(at_chest, !log.contains(": miss"), "a hit ends at the chest, a miss past: {shot:?} {log}");
        assert!(until(&mut game, 300, |g| field(g, "shots") == "-"), "the arrow is gone");
        let _ = game.turn_command("end");
    }
    assert!(shielded, "the mage cast Shield once");
}

/// A spell's impact shows when its bolt arrives, not while it flies (the mage's Fire Bolt at the hero).
#[test]
fn a_bolts_impact_waits_for_the_bolt() {
    if !crate::common::start("shots::a_bolts_impact_waits_for_the_bolt", 640, 360, 1.0 / 30.0) {
        return;
    }
    let (_tmp, mut game) = harbour_with("shots_bolt", (12, 55), (18, 52), true);
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    frames(&mut game, 5);
    rustpg_engine::srd::dice::seed(1);
    assert!(until_the_heros_turn(&mut game), "the hero's turn: {}", field(&game, "combat"));
    let _ = game.turn_command("end");
    assert!(until(&mut game, 600, |g| field(g, "shots").contains("fire-bolt")), "the mage casts Fire Bolt: {}", game.turn_command("log 4"));
    let mut flying = 0;
    while field(&game, "shots").contains("fire-bolt") {
        assert!(!field(&game, "fx").contains("fire"), "no burst while the bolt flies: fx={} shots={}", field(&game, "fx"), field(&game, "shots"));
        flying += 1;
        frames(&mut game, 1);
        assert!(flying < 300, "the bolt arrives");
    }
    assert!(flying > 3, "it flew a while: {flying} frames");
    assert!(until(&mut game, 5, |g| field(g, "fx").contains("fire")), "the burst when it arrives: fx={}", field(&game, "fx"));
}
