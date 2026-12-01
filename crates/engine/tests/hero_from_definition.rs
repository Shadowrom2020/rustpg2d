//! A new game without the character creator: the player character's definition makes the hero
//! (its class with subclass and choices, its level, its stat block's scores and proficiencies),
//! as a classed party member's definition makes it. With the creator on, the definition's
//! class, level and stat block stay out of it: the creator decides.
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it (CI does, with Vulkan's software renderer).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rustpg2d_engine::classes::HeroClass;
use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};
use rustpg2d_engine::srd::{Abilities, StatBlock};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            if e.file_name() != "saves" {
                copy(&src, &dst);
            }
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn said<'a>(status: &'a str, key: &str) -> &'a str {
    status.split_whitespace().find(|w| w.starts_with(key)).unwrap_or_default()
}

/// The example with its hero defined as an evoker of level 3: a stat block (INT 16, CON 14,
/// Arcana and History), the subclass, three cantrips and five spells for the spellbook.
fn game(root: &Path, creator: bool) -> Game {
    let mut project = Project::load(root).expect("the example project loads");
    project.config.creation.enabled = creator;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    let mut picks = BTreeMap::new();
    picks.insert("cantrips".to_string(), vec!["fire-bolt".to_string(), "light".into(), "ray-of-frost".into()]);
    picks.insert("spells".to_string(), ["magic-missile", "shield", "sleep", "mage-armor", "misty-step"].map(String::from).to_vec());
    hero.class = Some(HeroClass { class: "wizard".into(), subclass: "evocation".into(), picks });
    hero.level = 3;
    hero.stats = Some(StatBlock { abilities: Abilities([8, 14, 14, 16, 12, 10]), proficiencies: vec!["arcana".into(), "history".into()], hp: 99, ..Default::default() });
    Game::new(project, StartOptions { title: false, ..Default::default() }).expect("the game starts")
}

#[test]
fn the_heros_class_level_and_stat_block_come_from_its_definition_without_the_creator() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 360) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-hero-from-definition-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 20.0));

    // The creator off: the definition decides.
    let game_off = game(&tmp.join("proj"), false);
    let status = game_off.status();
    eprintln!("[hero] creator off: {} {} {} {} {} {}", said(&status, "class="), said(&status, "abilities="), said(&status, "hp="), said(&status, "slots="), said(&status, "levelup="), said(&status, "profs="));
    assert_eq!(said(&status, "class="), "class=wizard/evocation:3", "{status}");
    // The stat block's scores as written (the race's bonuses aren't added again).
    assert_eq!(said(&status, "abilities="), "abilities=STR8,DEX14,CON14,INT16,WIS12,CHA10", "{status}");
    // A d6 hit die at level 3 with CON +2: 6 + 2, then 4 + 2 twice (the stat block's 99 is not the hero's).
    assert_eq!(said(&status, "hp="), "hp=Some(20)", "{status}");
    // A wizard's slots at level 3: four of level 1, two of level 2.
    assert_eq!(said(&status, "slots="), "slots=1:4/4,2:2/2", "{status}");
    // Every choice made in the definition: no level-up window waits.
    assert_eq!(said(&status, "levelup="), "levelup=-", "{status}");
    let profs = said(&status, "profs=");
    for p in ["arcana", "history", "save:int", "save:wis"] {
        assert!(profs.contains(p), "{p} in {profs}");
    }
    // The spells it knows (cantrips and the spellbook).
    for s in ["fire-bolt", "magic-missile", "misty-step"] {
        assert!(status.contains(&format!("\"{s}\"")), "{s} known: {status}");
    }
    drop(game_off);

    // The creator on: the creator decides; the definition's class, level and stat block are left alone.
    let game_on = game(&tmp.join("proj"), true);
    let status = game_on.status();
    eprintln!("[hero] creator on: {} {} {}", said(&status, "class="), said(&status, "abilities="), said(&status, "hp="));
    assert_eq!(said(&status, "class="), "class=-", "{status}");
    assert_ne!(said(&status, "abilities="), "abilities=STR8,DEX14,CON14,INT16,WIS12,CHA10", "{status}");
    assert!(!status.contains("\"fire-bolt\""), "{status}");
    let _ = std::fs::remove_dir_all(&tmp);
}
