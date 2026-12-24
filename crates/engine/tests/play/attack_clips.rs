//! A fight's attacks play the attacker's attack clip (`Game::start_fight_strike`, from the attack roll in
//! `turns::make_attack`; missing for creatures and the hero in fights since 0.28's turn-based combat), and what is
//! seen of an attack waits for the clip's blow (`runtime/shown.rs`): on a scratch copy of the example, a test room
//! with the hero and a wolf beside him (its bite made sure to hit for 1, its hit points many, its AC low) and a bat
//! farther off: the hero's attack shows `player:strike` in `anims=` and takes the wolf's hit points at the roll, while its
//! number, the wolf's hurt clip waits (`shown=`) for the blow a few frames later; the wolf's bite shows `Wolf:strike`
//! while the hero's hit points drop, the hero's hurt clip and the number come with the blow, and the wolf's next move
//! waits for its clip. In a second fight a bat is drawn hovering, idle and biting (`chasm lift`: its pose's lowest
//! point over its feet, above the hero's standing pose's). Three more: a wolf whose bite knocks the hero prone (the next turn waits
//! for the hero's fall, `bodies=`, and the hero then stands up, `player:rising@`); a dagger thrown (out of the inventory at the roll,
//! but in `held=` until it leaves the hand, its pile waiting longer for its flight: `shown=` `:throw`, `:pile`); a finishing blow
//! (the Kill / Knock out question opens before the swing: no `player:strike` until it is answered). Also poison and a bystander (`expose_to_poison`): a villager (`combatant: false`, no
//! hit points) given a poison with damage and a condition stays alive, without the condition, and the hero gains no
//! experience.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// `NAME:strike` in `anims=` (also `NAME:strike>attack_…`, a clip chosen by what is held).
fn strikes(game: &Game, name: &str) -> bool {
    game.status().contains(&format!("\"{name}:strike"))
}

/// The wolf's hit points from `combat=`'s order (`-Wolf:HP/MAX`).
fn wolf_hp(game: &Game) -> i32 {
    let s = game.status();
    let at = s.find("-Wolf:").unwrap_or_else(|| panic!("the wolf in combat=: {s}"));
    s[at + 6..].split('/').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("the wolf's hit points in combat=: {s}"))
}

fn hero_hp(game: &Game) -> i32 {
    game.world.player_hp.unwrap_or(-1)
}

/// `numbers=`: the last damage numbers shown.
fn numbers(game: &Game) -> String {
    let s = game.status();
    let at = s.find(" numbers=[").expect("numbers= in the status");
    s[at..].split(']').next().unwrap_or_default().to_string()
}

/// `anims=` shows `who` in its hurt clip.
fn hurt(game: &Game, who: &str) -> bool {
    game.status().contains(&format!("\"{who}:hurt"))
}

/// The lowest point of `who`'s pose over its feet as drawn now (`chasm lift`: `pose_low=`, world pixels).
fn pose_low(game: &mut Game, who: &str) -> f32 {
    let said = game.chasm_command(&format!("lift {who}"));
    said.split("pose_low=").nth(1).and_then(|v| v.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{who}'s pose: {said}"))
}

#[test]
fn attacks_in_a_fight_play_the_attack_clip_and_poison_leaves_bystanders_alone() {
    if !crate::common::start("attack_clips::attacks_in_a_fight_play_the_attack_clip_and_poison_leaves_bystanders_alone", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("attack_clips");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("strikes", 48, 40);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (48.0 * 32.0, 40.0 * 32.0), grass);
    // The wolf at (4,6) (the hero comes beside it at (3,6) by the save `fight`); the villager far off at (44,6), where
    // the hero starts (at (43,6)) out of the wolf's sight.
    let uid = m.alloc_uid();
    let mut wolf = EntityInstance::new(uid, EntityKind::Character, "wolf_test", 4.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    wolf.name = "Wolf".into();
    m.entities.push(wolf);
    let uid = m.alloc_uid();
    let mut villager = EntityInstance::new(uid, EntityKind::Character, "villager", 44.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    villager.name = "Bystander".into();
    m.entities.push(villager);
    // A bat at (30,6), out of the others' sight, its bite made harmless (the save `bats` puts the hero beside it).
    let uid = m.alloc_uid();
    let mut bat = EntityInstance::new(uid, EntityKind::Character, "bat_test", 30.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    bat.name = "Bat".into();
    m.entities.push(bat);
    // Far from them and from each other (more than the 12 tiles a fight gathers): a wolf whose bite knocks the hero prone at (8,20), a
    // wolf that doesn't move at (30,20) for a thrown dagger, and one on its last hit point at (8,34) for a finishing blow.
    for (name, def, x, y) in [("Biter", "wolf_prone", 8.0, 20.0), ("Target", "wolf_still", 30.0, 20.0), ("Prey", "wolf_prey", 8.0, 34.0)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x * 32.0 + 16.0, y * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/strikes.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save_at = |x: f32, y: f32, weapon: &str| {
        let eq = if weapon.is_empty() { String::new() } else { format!("hero: (equipment: (weapon: Some((item: \"{weapon}\", count: 1)))), ") };
        format!("(version: 4, flags: [], vars: {{}}, entities: {{}}, fired: [], current_map: \"strikes\", player_pos: ({:.1}, {:.1}), player_facing: Right, {eq}day: 1, hour: 12.0)", x * 32.0 + 16.0, y * 32.0 + 16.0)
    };
    let save = |x: f32| save_at((x - 16.0) / 32.0, 6.0, "");
    std::fs::write(root.join("saves/start.ron"), save(43.0 * 32.0 + 16.0)).unwrap();
    std::fs::write(root.join("saves/fight.ron"), save(3.0 * 32.0 + 16.0)).unwrap();
    std::fs::write(root.join("saves/bats.ron"), save(29.0 * 32.0 + 16.0)).unwrap();
    std::fs::write(root.join("saves/prone.ron"), save_at(7.0, 20.0, "")).unwrap();
    std::fs::write(root.join("saves/throw.ron"), save_at(26.0, 20.0, "dagger")).unwrap();
    std::fs::write(root.join("saves/kill.ron"), save_at(7.0, 34.0, "club")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let wolf = project.db.character("wolf").expect("the example's wolf").clone();
    let mut def = wolf.clone();
    def.id = "wolf_test".into();
    def.triggers.clear();
    let stats = def.stats.as_mut().expect("the wolf's stat block");
    (stats.ac, stats.hp) = (1, 300);
    let bite = stats.attacks.first_mut().expect("the wolf's bite");
    (bite.bonus, bite.dice) = (40, "1".into());
    bite.on_hit.clear();
    project.db.characters.push(def.clone());
    // (Its bite knocks the hero prone, the example wolf's own.)
    let mut prone = def.clone();
    prone.id = "wolf_prone".into();
    prone.stats.as_mut().unwrap().attacks[0].on_hit = wolf.stats.as_ref().unwrap().attacks[0].on_hit.clone();
    project.db.characters.push(prone);
    let mut still = def.clone();
    still.id = "wolf_still".into();
    still.stats.as_mut().unwrap().speed_ft = 0;
    project.db.characters.push(still);
    let mut prey = def;
    prey.id = "wolf_prey".into();
    prey.stats.as_mut().unwrap().hp = 1;
    project.db.characters.push(prey);
    let mut bat = project.db.character("bat").expect("the example's bat").clone();
    bat.id = "bat_test".into();
    bat.triggers.clear();
    let stats = bat.stats.as_mut().expect("the bat's stat block");
    stats.hp = 300;
    let bite = stats.attacks.first_mut().expect("the bat's bite");
    (bite.bonus, bite.dice) = (-40, "1".into());
    project.db.characters.push(bat);
    // A poison with damage and a condition (Pale Tincture: 1d6, poisoned for a day).
    let mut vial = project.db.item("poison-basic-vial").expect("the example's basic poison").clone();
    vial.id = "pale_test".into();
    vial.poison = rustpg_engine::srd::poisons::PoisonDef::preset("pale-tincture");
    project.db.items.push(vial);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    // (The dice seeded above are the game's: held in place for `turn_command` too.)
    let _in = game.put_in_place();
    assert!(until(&mut game, 200, |g| field(g, "map") == "strikes" && !g.fading()), "the test room: {}", game.status());

    // Poison on the bystander, outside a fight: nothing happens to it.
    let xp = field(&game, "xp");
    game.console_command("poison(\"Bystander\", \"pale_test\")");
    frames(&mut game, 10);
    let s = game.status();
    assert_eq!(field(&game, "combat"), "off", "no fight here");
    assert!(s.contains("\"Bystander:"), "the bystander still stands there (anims=): {s}");
    assert_eq!(field(&game, "npc_effects"), "[]", "no poisoned condition on it");
    assert_eq!(field(&game, "xp"), xp, "no experience for the hero");

    // The fight: the hero beside the wolf, which starts it.
    game.load_game("fight").expect("the save beside the wolf loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(3,6)" && !g.fading()), "beside the wolf: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    let mut hero_struck = false;
    let mut wolf_struck = false;
    let (mut run, mut wolf_frames) = (0, 0);
    let mut bitten_while_striking = false;
    let mut wolf_hurt = false;
    let mut hero_hurt = false;
    for _ in 0..4000 {
        let c = field(&game, "combat");
        if c.split(':').nth(1) == Some("player") && !hero_struck {
            let before = wolf_hp(&game);
            let seen = numbers(&game);
            let said = game.turn_command("attack Wolf");
            assert!(strikes(&game, "player"), "the hero's attack clip as the roll is made ({said}): {}", game.status());
            hero_struck = true;
            // The rules at the roll; what is seen of it (the number, the wolf's hurt clip) at the blow, frames later.
            wolf_hurt = wolf_hp(&game) < before;
            assert_ne!(field(&game, "shown"), "-", "the hit waits for the blow: {}", game.status());
            assert_eq!(numbers(&game), seen, "no number before the blow");
            assert!(!hurt(&game, "Wolf"), "the wolf not hurt before the blow: {}", game.status());
            assert!(!game.heros_turn(), "waitturn waits for the blow too");
            let mut waited = 0;
            while field(&game, "shown") != "-" {
                assert!(strikes(&game, "player") && numbers(&game) == seen && !hurt(&game, "Wolf"), "nothing of the hit before the blow: {}", game.status());
                frames(&mut game, 1);
                waited += 1;
                assert!(waited < 20, "the blow lands: {}", game.status());
            }
            assert!(waited >= 1, "the blow lands after the roll");
            assert!(numbers(&game) != seen && hurt(&game, "Wolf"), "the number and the wolf's hurt clip at the blow ({waited} frames): {}", game.status());
            game.turn_command("end");
        } else if c.split(':').nth(1) == Some("player") {
            game.turn_command("end");
        }
        let hp = hero_hp(&game);
        frames(&mut game, 1);
        if strikes(&game, "Wolf") {
            wolf_struck = true;
            run += 1;
            wolf_frames = wolf_frames.max(run);
            if hero_hp(&game) < hp && !bitten_while_striking {
                bitten_while_striking = true;
                // The hit points at the roll; the hero's hurt clip and the number when the bite lands.
                assert!(field(&game, "shown") != "-" && !hurt(&game, "player"), "the bite's look waits for its blow: {}", game.status());
                let seen = numbers(&game);
                // (Its clip plays on meanwhile: counted.)
                for k in 0.. {
                    if field(&game, "shown") == "-" {
                        break;
                    }
                    assert!(k < 20, "the bite lands: {}", game.status());
                    frames(&mut game, 1);
                    if strikes(&game, "Wolf") {
                        run += 1;
                        wolf_frames = wolf_frames.max(run);
                    }
                }
                assert!(hurt(&game, "player") && numbers(&game) != seen, "the hero's hurt clip and the number as the bite lands: {}", game.status());
                hero_hurt = true;
            }
        } else {
            run = 0;
        }
        if hero_struck && wolf_struck && bitten_while_striking && !strikes(&game, "Wolf") {
            break;
        }
    }
    assert!(hero_hurt, "the hero's hurt clip: {}", game.status());

    // A bat fighting hovers: its pose's lowest point above the hero's (standing on his feet), idle and biting.
    game.load_game("bats").expect("the save beside the bat loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(29,6)" && !g.fading()), "beside the bat: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat").contains("Bat")), "the bat fights: {}", game.status());
    let mut bat_struck = false;
    for _ in 0..200 {
        let (bat, hero) = (pose_low(&mut game, "Bat"), pose_low(&mut game, "player"));
        assert!(bat > hero + 2.0, "the bat drawn hovering in the fight ({bat} over its feet, the hero {hero}): {}", game.status());
        bat_struck |= strikes(&game, "Bat");
        if field(&game, "combat").split(':').nth(1) == Some("player") {
            game.turn_command("end");
        }
        frames(&mut game, 1);
        if bat_struck && !strikes(&game, "Bat") {
            break;
        }
    }
    assert!(bat_struck, "the bat bit (its attack clip): {}", game.status());

    // The hero knocked prone: the fight waits for the fall (about a second at most) before the next turn, and the hero then stands up.
    game.load_game("prone").expect("the save beside the biting wolf loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(7,20)" && !g.fading()), "beside the biter: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat").contains("Biter")), "the biter fights: {}", game.status());
    let (mut fell_at, mut lay, mut rose) = (None, false, false);
    for k in 0..3000 {
        let mine = field(&game, "combat").split(':').nth(1) == Some("player");
        let bodies = field(&game, "bodies");
        // (From when the bite has landed: until then the hero is drawn standing.)
        if fell_at.is_none() && bodies.contains("player:falling") && field(&game, "shown") == "-" {
            fell_at = Some(k);
        }
        lay |= bodies.contains("player:lying");
        if let (Some(f), true) = (fell_at, mine) {
            // 20 frames a second: the fall played to its end (lying), or for the cap of a second.
            assert!(lay || k - f >= 18, "the hero's turn waits for the fall ({} frames, bodies={bodies}): {}", k - f, game.status());
            for _ in 0..4 {
                frames(&mut game, 1);
                rose |= field(&game, "bodies").contains("player:rising@");
            }
            assert!(rose, "the hero stands up at the turn (rising): {}", game.status());
            assert!(!game.heros_turn(), "waitturn waits while the hero stands up");
            assert!(until(&mut game, 40, |g| g.heros_turn()), "up again: {}", game.status());
            assert!(!field(&game, "bodies").contains("player:"), "standing: {}", game.status());
            break;
        }
        if mine {
            game.turn_command("end");
        }
        frames(&mut game, 1);
    }
    assert!(fell_at.is_some() && rose, "the hero was knocked prone and stood up: {}", game.status());

    // A thrown dagger: out of the hand by the rules at the roll, but seen in it until it leaves, its pile seen when it lands.
    game.load_game("throw").expect("the save with a dagger loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(26,20)" && !g.fading()), "with the dagger: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat").contains("Target")), "the target fights: {}", game.status());
    assert!(until(&mut game, 2000, |g| g.heros_turn()), "the hero's turn: {}", game.status());
    let said = game.turn_command("attack Target throw");
    let weapon = game.world.hero.equipment.item(rustpg_engine::defs::EquipSlot::Weapon).map(str::to_string);
    assert_eq!(weapon, None, "the dagger left the inventory at the roll ({said}): {}", game.status());
    let held = |g: &Game| g.status().contains("player:dagger@");
    assert!(held(&game), "but it is seen in the hand ({said}): {}", game.status());
    let shown = field(&game, "shown");
    assert!(shown.contains(":throw") && shown.contains(":pile"), "the release and the pile wait ({said}): {}", game.status());
    let (mut in_hand, mut pile) = (0, 0);
    for _ in 0..60 {
        let shown = field(&game, "shown");
        if shown.contains(":throw") {
            in_hand += 1;
            assert!(held(&game), "in the hand until the release: {}", game.status());
        } else {
            assert!(!held(&game), "out of the hand from the release: {}", game.status());
        }
        pile += usize::from(shown.contains(":pile"));
        if shown == "-" {
            break;
        }
        frames(&mut game, 1);
    }
    assert!(in_hand >= 1 && pile > in_hand, "the dagger left the hand ({in_hand} frames) before its pile was seen ({pile} frames): {}", game.status());

    // A finishing blow: Kill or Knock out is asked before the swing; the clip starts on the answer, the blow lands at its hit moment.
    game.load_game("kill").expect("the save beside the prey loads");
    assert!(until(&mut game, 600, |g| field(g, "tile") == "(7,34)" && !g.fading()), "beside the prey: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat").contains("Prey")), "the prey fights: {}", game.status());
    let mut asked = false;
    for _ in 0..6 {
        assert!(until(&mut game, 2000, |g| g.heros_turn()), "the hero's turn: {}", game.status());
        let seen = numbers(&game);
        let said = game.turn_command("attack Prey");
        if !game.turn_command("menu").starts_with("finish[") {
            // (A miss, a natural 1: again next turn.)
            assert!(until(&mut game, 60, |g| field(g, "shown") == "-"), "the miss is seen: {}", game.status());
            game.turn_command("end");
            continue;
        }
        asked = true;
        assert!(!strikes(&game, "player"), "no swing while the question is open ({said}): {}", game.status());
        assert!(field(&game, "shown").contains(":asked"), "what the blow shows is set aside: {}", game.status());
        frames(&mut game, 6);
        assert!(!strikes(&game, "player") && numbers(&game) == seen && game.turn_command("menu").starts_with("finish["), "still asking, no swing: {}", game.status());
        game.turn_command("pick 0");
        assert!(strikes(&game, "player"), "the swing starts on the answer: {}", game.status());
        let shown = field(&game, "shown");
        assert!(shown != "-" && !shown.contains(":asked"), "the blow is still to land: {}", game.status());
        let mut waited = 0;
        while field(&game, "shown") != "-" {
            assert!(numbers(&game) == seen, "nothing of the blow before it lands: {}", game.status());
            frames(&mut game, 1);
            waited += 1;
            assert!(waited < 20, "the blow lands: {}", game.status());
        }
        assert!(waited >= 1 && numbers(&game) != seen, "the number when the blow lands ({waited} frames): {}", game.status());
        break;
    }
    assert!(asked, "the finishing blow's question: {}", game.status());
    eprintln!("[attack_clips] the prone fall from frame {fell_at:?}; the dagger in the hand {in_hand} frames, its pile waiting {pile}");
    assert!(hero_struck && wolf_hurt, "the hero's attack hit the wolf (AC 1): {}", game.status());
    assert!(wolf_struck, "the wolf's attack clip: {}", game.status());
    assert!(bitten_while_striking, "the bite's damage lands while the wolf's clip plays: {}", game.status());
    // 0.5 s at 20 frames a second: the AI's next move waited for the whole clip.
    assert!(wolf_frames >= 9, "the wolf's clip played out ({wolf_frames} frames in a row)");
}
