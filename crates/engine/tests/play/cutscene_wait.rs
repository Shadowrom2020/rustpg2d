//! A cut-scene's walk waits for the walkers that really move (`blocked` in `runtime/execute.rs`): a
//! character switched off (or indoors on its schedule) keeps the target it was given but never
//! gets there, and must not hold the events after it; one that walks holds them until it arrives.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

fn custom(name: &str) -> TriggerOn {
    TriggerOn::Custom { name: name.into() }
}

#[test]
fn a_walk_waits_for_walkers_that_move_only() {
    if !crate::common::start("cutscene_wait::a_walk_waits_for_walkers_that_move_only", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("cutscene-wait");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves").join("quick.ron");
    // (The village at noon, the hero on tile (40,30): no intro.)
    std::fs::write(&save, "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1296.0, 976.0), player_facing: Up, hour: 12.0)").unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let villager = project.db.characters.iter_mut().find(|d| d.id == "villager").expect("the example has a villager");
    let walk = |x, y| Action::WalkTo { target: "self".into(), x, y };
    let flag = |name: &str| Action::SetFlag { name: name.into(), value: true };
    // Switched off, then sent far away: a target it never reaches.
    let mut stale = Trigger::new(custom("stale_walk"));
    stale.actions = vec![Action::SetActive { target: "self".into(), active: false }, walk(2, 2), flag("stale_walked")];
    // Sent six tiles south of the hero: the next action waits until it is there.
    let mut real = Trigger::new(custom("real_walk"));
    real.actions = vec![walk(40, 36), flag("real_walked")];
    villager.triggers.extend([stale, real]);
    let mut game = Game::new(project, StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "village" && !g.fading()), "the village: {}", game.status());
    frames(&mut game, 5);

    let away = game.add_stand_in(EntityKind::Character, "villager").expect("a villager beside the hero");
    assert!(game.raise(&custom("stale_walk"), EventOwner::Entity(away)), "its walk starts");
    assert!(until(&mut game, 20, |g| g.world.flag("stale_walked")), "a walker switched off holds nothing: {}", game.status());

    let walker = game.add_stand_in(EntityKind::Character, "villager").expect("another villager beside the hero");
    assert!(game.raise(&custom("real_walk"), EventOwner::Entity(walker)), "its walk starts");
    frames(&mut game, 10);
    assert!(!game.world.flag("real_walked"), "half a second later it still walks, the next action waits: {}", game.status());
    assert!(until(&mut game, 400, |g| g.world.flag("real_walked")), "it arrives and the next action runs: {}", game.status());
}
