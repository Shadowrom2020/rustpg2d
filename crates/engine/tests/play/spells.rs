//! Spells by the SRD 5.2.1 (ROADMAP, SRD 5.2.1 part 6) in a fight on a scratch copy of the example,
//! in a test room: a wizard's Chill Touch (a melee spell attack whose target can't regain hit
//! points), Hold Person (the target saves again at the end of each of its turns), Sleep
//! (Incapacitated, then Unconscious after a second failed save; its concentration ends Hold Person's), Vampiric Touch (half the damage
//! heals the caster; used again on a later turn without a slot), Magic Missile's three darts and
//! True Strike's weapon attack;
//! a paladin's Shining Smite, offered right after a melee hit (`SpellCast::AfterHit`), its damage
//! joining the hit's and attacks against the target having Advantage after it. The foes' saves
//! and armor are made poor (every ability 1, AC 1) so the dice don't decide what is checked.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room: the hero at 3,6, a goblin beside them at 4,6, two giant rats at 10,6 and 10,7;
/// the hero a `class` of level 5 with `spells` known and prepared, hit points to spare.
fn room(tmp: &Scratch, class: &str, spells: &[&str]) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("spellroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x, y) in [("goblin", "Gob", 4, 6), ("giant-rat", "RatA", 10, 6), ("giant-rat", "RatB", 10, 7)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/spellroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"spellroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    // (Vampiric Touch is the starter library's, not the example's.)
    let library = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/spells.ron")).unwrap();
    let library: Vec<rustpg_engine::skills::SpellDef> = ron::from_str(&library).expect("the library's spells");
    project.db.spells.extend(library.into_iter().filter(|d| d.id == "vampiric-touch"));
    for c in project.db.characters.iter_mut().filter(|c| c.id == "goblin" || c.id == "giant-rat") {
        let s = c.stats.get_or_insert_with(StatBlock::default);
        s.abilities = Abilities([1; 6]);
        s.ac = 1;
        s.hp = 300;
        // (Hold Person takes Humanoids alone, and the SRD's goblins are Fey.)
        s.creature_type = "humanoid".into();
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "spellroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: class.into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 5;
    // (INT and CHA 20: a spell save DC of 16, which a foe's WIS 1 never meets; CON 30 keeps
    // concentration through the foes' bites.)
    game.world.person.abilities = Abilities([16, 12, 30, 20, 10, 20]);
    game.world.hero.slots_spent = [0; 9];
    game.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    game.world.hero.prepared = spells.iter().map(|s| s.to_string()).collect();
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    // (A focus for the spells with a material component.)
    game.console_command(r#"give_item("component-pouch", 1)"#);
    frames(&mut game, 3);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    game
}

/// Plays on until it is the hero's turn (the foes' AI plays theirs).
fn my_turn(game: &mut Game) {
    assert!(until(game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-"), "the hero's turn: {}", field(game, "combat"));
}

/// The hero ends the turn and the next one comes.
fn next_turn(game: &mut Game) {
    assert_eq!(game.turn_command("end"), "ok");
    frames(game, 2);
    my_turn(game);
}

fn log(game: &mut Game) -> String {
    game.turn_command("log 40")
}

/// The conditions of the character named `name` (status `npc_effects=[…]`), `+`-joined.
fn effects_of(game: &Game, name: &str) -> String {
    npc_effects(game).split("\", \"").map(|s| s.trim_matches('"').to_string()).find(|s| s.starts_with(&format!("{name}:"))).unwrap_or_default()
}

/// The status's `npc_effects=[…]` whole (its entries hold spaces).
fn npc_effects(game: &Game) -> String {
    let status = game.status();
    let at = status.find("npc_effects=[").map(|i| i + "npc_effects=[".len()).unwrap_or(status.len());
    status[at..].split(']').next().unwrap_or_default().to_string()
}

#[test]
fn a_wizard_casts_by_the_srd_5_2_rules() {
    if !crate::common::start("spells::a_wizard_casts_by_the_srd_5_2_rules", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("spells_wizard");
    let mut game = room(&tmp, "wizard", &["chill-touch", "magic-missile", "true-strike", "hold-person", "sleep", "vampiric-touch"]);
    my_turn(&mut game);

    // Chill Touch: Touch, a melee spell attack; on a hit the target can't regain hit points.
    assert_eq!(game.turn_command("cast chill-touch Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Chill Touch"), "{l}");
    assert!(effects_of(&game, "Gob").contains("buff:chill-touch"), "no healing on the goblin: {}", npc_effects(&game));
    next_turn(&mut game);

    // Magic Missile: three darts, each its own 1d4 + 1.
    assert_eq!(game.turn_command("cast magic-missile Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    let lines: Vec<&str> = l.split(" | ").collect();
    let at = lines.iter().position(|x| x.contains("Magic Missile (slot 1)")).unwrap_or_else(|| panic!("{l}"));
    let darts = lines[at + 1..].iter().take_while(|x| x.rsplit(": ").next().is_some_and(|n| n.parse::<u32>().is_ok())).count();
    assert_eq!(darts, 3, "three darts, each its own damage: {l}");
    next_turn(&mut game);

    // Hold Person: Paralyzed, and the save again at the end of each of the goblin's turns.
    assert_eq!(game.turn_command("cast hold-person Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(effects_of(&game, "Gob").contains("paralyzed"), "{} | {l}", npc_effects(&game));
    next_turn(&mut game);
    let l = log(&mut game);
    assert!(l.contains("Hold Person holds"), "the goblin's save at the end of its turn: {l}");
    assert!(effects_of(&game, "Gob").contains("paralyzed"), "{}", npc_effects(&game));

    // Sleep: a 5-foot sphere; Incapacitated, then Unconscious after the second failed save.
    // (Its concentration ends Hold Person's: the goblin is no longer Paralyzed.)
    assert_eq!(game.turn_command("cast sleep RatA"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(effects_of(&game, "RatA").contains("incapacitated"), "{} | {l}", npc_effects(&game));
    assert!(!effects_of(&game, "Gob").contains("paralyzed"), "one concentration at a time: {}", npc_effects(&game));
    next_turn(&mut game);
    let l = log(&mut game);
    assert!(l.contains("Giant Rat: Unconscious"), "{l}");
    assert!(effects_of(&game, "RatA").contains("unconscious"), "the second save failed: {} | {l}", npc_effects(&game));

    // Vampiric Touch: half the necrotic damage heals the caster; again on a later turn, no slot.
    game.world.hero.hp = Some(900);
    let spent = game.world.hero.slots_spent;
    assert_eq!(game.turn_command("cast vampiric-touch Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(game.world.hero.hp.unwrap_or(0) > 900, "the caster healed: {:?} | {l}", game.world.hero.hp);
    assert_eq!(game.world.hero.slots_spent[2], spent[2] + 1, "a 3rd-level slot");
    next_turn(&mut game);
    let spent = game.world.hero.slots_spent;
    assert_eq!(game.turn_command("cast vampiric-touch Gob slot 0"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Vampiric Touch (again)"), "{l}");
    assert_eq!(game.world.hero.slots_spent, spent, "used again: no slot");
    next_turn(&mut game);

    // True Strike: an attack with the hero's own weapon (or fists), the spell's name on it.
    assert_eq!(game.turn_command("cast true-strike Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Alex: True Strike") && l.contains("Alex > Goblin Archer (True Strike"), "{l}");
}

#[test]
fn a_paladin_smites_with_shining_smite_after_a_hit() {
    if !crate::common::start("spells::a_paladin_smites_with_shining_smite_after_a_hit", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("spells_paladin");
    let mut game = room(&tmp, "paladin", &["shining-smite"]);
    my_turn(&mut game);
    // (Not on its own: right after a melee hit.)
    assert_eq!(game.turn_command("cast shining-smite Gob"), "Cast it right after a melee hit");
    let spent = game.world.hero.slots_spent;
    assert_eq!(game.turn_command("attack Gob strike"), "ok");
    assert!(until(&mut game, 200, |g| field(g, "react").contains("smite_spell")), "the smite asked after the hit: react={} | {}", field(&game, "react"), game.turn_command("log 6"));
    let menu = game.turn_command("menu");
    let k = menu.trim_start_matches(|c: char| c != '[').trim_matches(|c| c == '[' || c == ']').split(" | ").find(|r| r.contains("Shining Smite")).and_then(|r| r.trim_start_matches('>').split(':').next()).and_then(|n| n.parse::<usize>().ok()).unwrap_or_else(|| panic!("a Shining Smite row: {menu}"));
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 4);
    let l = game.turn_command("log 10");
    assert!(l.contains("Shining Smite (slot 2) +"), "{l}");
    assert_eq!(game.world.hero.slots_spent[1], spent[1] + 1, "a 2nd-level slot");
    assert!(effects_of(&game, "Gob").contains("buff:shining-smite"), "attacks against the goblin have Advantage: {}", npc_effects(&game));
}

/// The rows of the open fight menu (`turn menu`: `kind[0:label | >1:label…]`).
fn menu_rows(game: &mut Game) -> Vec<String> {
    let menu = game.turn_command("menu");
    menu.trim_start_matches(|c: char| c != '[').trim_matches(|c| c == '[' || c == ']').split(" | ").map(|r| r.trim_start_matches('>').to_string()).collect()
}

/// The hero hits the goblin until the smite is asked (a miss: the next turn); the menu's rows then.
fn hit_until_asked(game: &mut Game) -> Vec<String> {
    for _ in 0..12 {
        if game.turn_command("attack Gob strike") != "ok" {
            next_turn(game);
            continue;
        }
        if until(game, 60, |g| field(g, "react").contains("smite_spell")) {
            return menu_rows(game);
        }
    }
    panic!("no hit in twelve turns: {}", log(game));
}

#[test]
fn paladins_smite_casts_divine_smite_once_a_long_rest_without_a_slot() {
    if !crate::common::start("spells::paladins_smite_casts_divine_smite_once_a_long_rest_without_a_slot", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("spells_paladins_smite");
    // (No spell prepared: Paladin's Smite keeps Divine Smite prepared.)
    let mut game = room(&tmp, "paladin", &[]);
    my_turn(&mut game);
    // Paladin's Smite is no action of its own (SRD 5.2.1): no row in the Class window.
    assert!(!game.turn_command("class paladins-smite Gob").eq("ok"), "no class action of its own");
    let resources = |g: &Game| field(g, "resources");
    assert!(resources(&game).contains("player:paladins-smite:1/1"), "{}", resources(&game));
    // After a hit: one Divine Smite, cast without a slot.
    let spent = game.world.hero.slots_spent;
    let rows = hit_until_asked(&mut game);
    let smites: Vec<&String> = rows.iter().filter(|r| r.contains("Divine Smite")).collect();
    assert_eq!(smites.len(), 1, "Divine Smite once: {rows:?}");
    assert!(smites[0].contains("(no slot)"), "the free casting first: {rows:?}");
    let k = smites[0].split(':').next().and_then(|n| n.parse::<usize>().ok()).unwrap();
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 4);
    let l = game.turn_command("log 10");
    assert!(l.contains("Divine Smite (no slot) +"), "{l}");
    assert_eq!(game.world.hero.slots_spent, spent, "no slot spent");
    assert!(resources(&game).contains("player:paladins-smite:0/1"), "the free casting used: {}", resources(&game));
    // The next hit: Divine Smite with a slot.
    next_turn(&mut game);
    let rows = hit_until_asked(&mut game);
    let smites: Vec<&String> = rows.iter().filter(|r| r.contains("Divine Smite")).collect();
    assert_eq!(smites.len(), 1, "Divine Smite once: {rows:?}");
    assert!(smites[0].contains("(slot 1)"), "now with a slot: {rows:?}");
    let k = smites[0].split(':').next().and_then(|n| n.parse::<usize>().ok()).unwrap();
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 4);
    assert_eq!(game.world.hero.slots_spent[0], spent[0] + 1, "a 1st-level slot");
    // A long rest gives the free casting back.
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 2000, |g| field(g, "combat") == "off"), "the fight ends: {}", field(&game, "combat"));
    game.console_command("long_rest()");
    assert!(until(&mut game, 400, |g| resources(g).contains("player:paladins-smite:1/1")), "back after a long rest: {}", resources(&game));
}
