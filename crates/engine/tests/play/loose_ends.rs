//! Loose ends of fights and chasms (0.43), on a scratch copy of the example in a test room of grass:
//!
//! - a wolf knocked prone falls in its `die` clip and, at its turn, stands up by the clip played back
//!   (`bodies=` `Wolf:rising@P`), its bite waiting for it; the hero knocked prone stands up at their turn with half
//!   their whole speed spent (`combat=` `MOVED/SPEED`: 15/30, not a crawler's 7/15, "Move 8/15 ft" on the bar);
//! - a goblin with a scimitar and a shortbow (it holds its bow) next to the hero strikes with the scimitar, never
//!   the bow at disadvantage, and is seen to: its one-handed swing (`anims=` `strike>attack_1h`), not its bow drawn;
//! - `turn attack` finds the goblin by its name in `combat=`, by the name shown (`Goblin Archer`, words) and by its
//!   definition's id;
//! - a bystander (no combatant) saved at the bottom of a chasm stands on the rim it fell from when the save loads.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::ground::ChasmFloor;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// Whose turn it is in `combat=` (`ROUND:WHO:…`).
fn turn_of(game: &Game) -> String {
    field(game, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

/// `combat=`'s `MOVED/SPEED` of the turn.
fn moved(game: &Game) -> (u32, u32) {
    let c = field(game, "combat");
    let m = c.split(':').nth(2).unwrap_or_default();
    let (a, b) = m.split_once('/').unwrap_or_else(|| panic!("MOVED/SPEED in combat={c}"));
    (a.parse().unwrap(), b.parse().unwrap())
}

#[test]
fn standing_up_a_goblin_s_blade_and_names_in_fights() {
    if !crate::common::start("loose_ends::standing_up_a_goblin_s_blade_and_names_in_fights", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("loose_ends");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("loose", 48, 40);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (48.0 * 32.0, 40.0 * 32.0), grass);
    // A wolf at (4,6) (the hero beside it at (3,6)); far off a goblin at (30,24) (the hero beside it at (29,24)), not named:
    // `combat=` shows its definition's id, the game its definition's name.
    let uid = m.alloc_uid();
    let mut wolf = EntityInstance::new(uid, EntityKind::Character, "wolf_test", 4.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    wolf.name = "Wolf".into();
    m.entities.push(wolf);
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Character, "goblin_test", 30.0 * 32.0 + 16.0, 24.0 * 32.0 + 31.0));
    rustpg_engine::map::io::save(&m, &root.join("maps/loose.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save_at = |x: f32, y: f32| format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"loose\", player_pos: ({:.1}, {:.1}), player_facing: Right, day: 1, hour: 12.0)", x * 32.0 + 16.0, y * 32.0 + 16.0);
    std::fs::write(root.join("saves/wolf.ron"), save_at(3.0, 6.0)).unwrap();
    std::fs::write(root.join("saves/goblin.ron"), save_at(29.0, 24.0)).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    // The wolf: its bite always hits for 1, nothing more; many hit points, so the fight goes on.
    let mut wolf = project.db.character("wolf").expect("the example's wolf").clone();
    wolf.id = "wolf_test".into();
    wolf.triggers.clear();
    let stats = wolf.stats.as_mut().expect("the wolf's stat block");
    stats.hp = 300;
    let bite = stats.attacks.first_mut().expect("the wolf's bite");
    (bite.bonus, bite.dice) = (40, "1".into());
    bite.on_hit.clear();
    project.db.characters.push(wolf);
    // The goblin archer as the example has it (a scimitar and a shortbow, the bow in its hands), beside the
    // hero, its blows of 1, many hit points.
    let mut goblin = project.db.character("goblin").expect("the example's goblin").clone();
    goblin.id = "goblin_test".into();
    goblin.triggers.clear();
    let stats = goblin.stats.as_mut().expect("the goblin's stat block");
    (stats.hp, stats.speed_ft) = (300, 30);
    for a in &mut stats.attacks {
        a.dice = "1".into();
    }
    assert!(stats.attacks.iter().any(|a| a.reach_ft > 0) && stats.attacks.iter().any(|a| a.range_ft > 0), "a blade and a bow");
    project.db.characters.push(goblin);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/wolf.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == "loose" && field(g, "tile") == "(3,6)" && !g.fading()), "the test room: {}", game.status());
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);

    // The wolf knocked prone: it falls, and at its turn stands up (the clip played back) before it bites.
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| g.status().contains(" -Wolf:")), "a fight: {}", game.status());
    assert!(until(&mut game, 2000, |g| g.heros_turn()), "the hero's turn: {}", game.status());
    let (_, speed) = moved(&game);
    assert!(speed >= 25, "the hero's speed standing: {}", game.status());
    game.console_command("apply_condition(\"Wolf\", \"prone\", 0)");
    assert!(until(&mut game, 60, |g| field(g, "bodies").contains("Wolf:lying")), "the wolf falls and lies: {}", game.status());
    // (And the hero: prone when their next turn starts.)
    game.console_command("apply_condition(\"player\", \"prone\", 0)");
    assert!(until(&mut game, 60, |g| field(g, "bodies").contains("player:lying")), "the hero lies: {}", game.status());
    game.turn_command("end");
    let (mut rose, mut frames_rising, mut bit_while_rising) = (false, 0, false);
    for _ in 0..400 {
        frames(&mut game, 1);
        let bodies = field(&game, "bodies");
        if bodies.contains("Wolf:rising@") {
            rose = true;
            frames_rising += 1;
            bit_while_rising |= game.status().contains("\"Wolf:strike");
        }
        if turn_of(&game) == "player" {
            break;
        }
    }
    assert!(rose, "the wolf stood up by its clip (Wolf:rising@): {}", game.status());
    // 0.5 s at 20 frames a second.
    assert!(frames_rising >= 8, "the whole rise was seen ({frames_rising} frames)");
    assert!(!bit_while_rising, "no bite while it stands up");
    assert!(game.turn_command("log 20").contains("Wolf >"), "the wolf bit once up: {}", game.turn_command("log 20"));
    // The hero stands up at their turn: half of the whole speed spent, the whole speed the turn's.
    assert!(until(&mut game, 40, |g| g.heros_turn()), "the hero up again: {}", game.status());
    assert_eq!(moved(&game), (speed / 2, speed), "standing up costs half the hero's speed standing: {}", game.status());

    // The goblin beside the hero: its scimitar, not its bow (a ranged attack within 5 ft has disadvantage).
    game.load_game("goblin").expect("the save beside the goblin loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(29,24)" && !g.fading()), "beside the goblin: {}", game.status());
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| g.status().contains("-goblin_test:")), "the goblin fights: {}", game.status());
    let mut names = 0;
    let mut goblin_attacks = 0;
    let mut swung = false;
    for _ in 0..4000 {
        if game.heros_turn() {
            // By the name shown (words), by the definition's id; never by a name nobody has.
            assert!(game.turn_command("attack Nobody").starts_with("no fighter"), "no such fighter");
            let said = match names {
                0 => game.turn_command("attack Goblin Archer"),
                1 => game.turn_command("attack goblin_test"),
                _ => game.turn_command("attack goblin archer strike"),
            };
            assert!(!said.starts_with("no fighter"), "the goblin found ({names}): {said}");
            names += 1;
            assert!(until(&mut game, 60, |g| field(g, "shown") == "-"), "the hero's attack is seen: {}", game.status());
            game.turn_command("end");
        }
        frames(&mut game, 1);
        // (Seen as a swing too: never its bow's draw for the blade's blow.)
        let s = game.status();
        assert!(!s.contains("\"goblin_test:strike>attack_bow"), "no bow drawn for the scimitar: {s}");
        swung |= s.contains("\"goblin_test:strike>attack_1h");
        let log = game.turn_command("log 40");
        goblin_attacks = log.matches("Goblin Archer >").count();
        assert!(!log.contains("(Shortbow)"), "no shot point blank: {log}");
        if goblin_attacks >= 2 && names >= 3 {
            break;
        }
    }
    let log = game.turn_command("log 40");
    assert!(goblin_attacks >= 2 && log.contains("(Scimitar)"), "the goblin struck with its scimitar: {log}");
    assert!(swung, "its blade's blow seen as a one-handed swing (attack_1h)");
    assert!(log.contains("> Goblin Archer"), "the hero's attacks on the goblin: {log}");
    eprintln!("[loose_ends] the wolf rose in {frames_rising} frames; {log}");
}

#[test]
fn a_bystander_saved_in_a_chasm_stands_on_its_rim() {
    if !crate::common::start("loose_ends::a_bystander_saved_in_a_chasm_stands_on_its_rim", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("loose_ends_bystander");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let grass = project.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
    project.db.materials.push(rustpg_engine::ground::MaterialDef { id: "t_shallow".into(), name: "t_shallow".into(), depth: 64.0, floor: ChasmFloor::Dark, ..grass });
    let mut m = Map::new("rimroom", 20, 10);
    let g = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 10.0 * 32.0), g);
    let v = m.material_value("t_shallow").unwrap();
    m.ground.paint_rect((8.0 * 32.0, 0.0), (10.0 * 32.0, 10.0 * 32.0), v);
    let uid = m.alloc_uid();
    let mut villager = EntityInstance::new(uid, EntityKind::Character, "villager", 11.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
    villager.name = "Bystander".into();
    m.entities.push(villager);
    rustpg_engine::map::io::save(&m, &root.join("maps/rimroom.map")).unwrap();
    // A save from before the mend: the bystander at the bottom of the chasm (8,3), fallen from the rim (7,3).
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = format!(
        "(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{\"rimroom\": {{{uid}: (active: true, x: {:.1}, y: {:.1}, facing: Down, in_chasm: Some((7, 3)))}}}}, fired: [], current_map: \"rimroom\", player_pos: (80.0, 112.0), player_facing: Right, day: 1, hour: 12.0)",
        8.0 * 32.0 + 16.0,
        3.0 * 32.0 + 31.0
    );
    std::fs::write(root.join("saves/down.ron"), save).unwrap();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/down.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == "rimroom" && !g.fading()), "the room: {}", game.status());
    frames(&mut game, 10);
    let said = game.chasm_command("lift Bystander");
    assert!(said.starts_with("lift=0.0 ") && said.ends_with("chasm=- last=-"), "the bystander stands at the rim's height, nobody down there: {said}");
    // On the rim it fell from: a tile of ground beside the chasm.
    assert_eq!(game.named_entity_tile("Bystander"), Some((7.0, 3.0)), "on the rim: {}", game.status());
    assert_eq!(game.chasm_command("at 7 3"), "- chasm=- last=-");
}
