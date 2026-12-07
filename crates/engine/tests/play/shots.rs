//! Arrows fly in a straight line from the shooter's hand to the target's chest (`shots=`): the hero
//! on the harbour's pier (its deck 12 px over the water) shoots with a bow at a foe on the quay; the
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

#[test]
fn an_arrow_from_the_pier_flies_from_the_hand_to_the_chest_of_a_foe_on_the_quay() {
    if !crate::common::start("shots::an_arrow_from_the_pier_flies_from_the_hand_to_the_chest_of_a_foe_on_the_quay", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("shots");
    let root = tmp.join("proj");
    example_copy(&root);
    // A foe on the quay west of the pier (its deck: tiles 29..36 of rows 16 and 17), the hero out on the deck.
    let path = root.join("maps/harbour.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the harbour loads");
    let uid = m.alloc_uid();
    let mut foe = EntityInstance::new(uid, EntityKind::Character, "shot_foe", 25.0 * 32.0 + 16.0, 17.0 * 32.0 + 31.0);
    foe.name = "Foe".into();
    m.entities.push(foe);
    rustpg_engine::map::io::save(&m, &path).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (33.0 * 32.0 + 16.0, 17.0 * 32.0 + 16.0);
    let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"harbour\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Left, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The example's guard as a foe that stays where it is.)
    let mut def = project.db.character("guard").expect("the example's guard").clone();
    (def.id, def.name, def.hostile, def.faction) = ("shot_foe".into(), "Foe".into(), true, "monsters".into());
    def.triggers.clear();
    project.db.characters.push(def);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "harbour" && !g.fading()), "the harbour: {}", game.status());
    assert_eq!(field(&game, "deck").split('/').next(), Some("12.0"), "the hero stands on the deck");
    game.console_command("give_item(\"bow\", 1)");
    game.console_command("give_item(\"arrows\", 20)");
    assert!(game.item_command("equip", "bow").contains("ok"), "the bow in the hands");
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
            if let Some(shot) = first_shot(&game).filter(|s| s.from.0 < 30.0) {
                // From the quay (its ground, no deck) at the hero: its hand at a hand's height over the quay.
                assert!((8.0..=34.0).contains(&shot.from.2), "the foe's hand: {shot:?}");
                let at_hero = (shot.to.0 - 33.5).abs() < 0.4 && (shot.to.1 - 17.97).abs() < 0.4;
                assert!(!at_hero || (12.0 + 14.0..=12.0 + 34.0).contains(&shot.to.2), "at the hero's chest over the deck: {shot:?}");
                assert!(at_hero || shot.to.0 > 34.0, "or past the hero: {shot:?}");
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
        // (In a fight the feet stand at the tile's front: 33.5, 17.97.)
        assert!((fx - 33.5).abs() < 0.4 && (fy - 17.97).abs() < 0.4, "it leaves the hero (33.5, 18.0): {shot:?}");
        assert!((12.0 + 10.0..=12.0 + 34.0).contains(&fh), "at a hand's height over the deck (12 px): {shot:?}");
        let (tx, ty, th) = shot.to;
        if hit {
            // At the foe's chest, over the quay's ground.
            assert!((tx - 25.5).abs() < 0.5 && (ty - 17.97).abs() < 0.5, "it ends at the foe (25.5, 18.0): {shot:?} {log}");
            assert!((14.0..=34.0).contains(&th), "at its chest: {shot:?}");
        } else {
            // Past the foe, further west.
            assert!(tx < 25.5 - 1.0, "it flies on past the foe: {shot:?} {log}");
        }
        assert!(until(&mut game, 300, |g| field(g, "shots") == "-"), "the arrow is gone: shots={}", field(&game, "shots"));
        let _ = game.turn_command("end");
    }
    eprintln!("[shots] the foe shot {foe_shots} times");
}
