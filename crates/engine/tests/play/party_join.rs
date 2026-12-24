//! Joining and leaving the party, on a scratch copy of the example in a test room: a character's *Joined the party*
//! and *Left the party* triggers fire once for each join and each leave, whichever way (a script's `follow()` /
//! `stop_following()`, the *Companion* action), and not when a game is loaded with the party already together;
//! `give_xp(amount, "name")` levels that member alone (its choices wait for the level-up window) and leaves the hero's
//! experience alone; a name that is no party member gets nothing.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room: the hero (a level 3 fighter) at 3,6 and Kit (the definition `guard_f`, made a level 1 fighter)
/// beside them, whose own triggers count joins and leaves in the variables `joined` / `left`.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("joinroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "kit".into();
    // (Its own triggers, in the map file: a loaded game reads the definitions again from the project's files.)
    let count = |var: &str| vec![Action::SetVar { name: var.into(), op: rustpg_engine::events::VarOp::Add, value: 1 }];
    e.triggers = vec![Trigger { actions: count("joined"), ..Trigger::new(TriggerOn::JoinedParty) }, Trigger { actions: count("left"), ..Trigger::new(TriggerOn::LeftParty) }];
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/joinroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"joinroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.progression.enabled = true;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
        c.level = 1;
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "joinroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 3;
    game.world.hero.xp = 900;
    game
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.vars.get(name).copied().unwrap_or(0)
}

fn kit(game: &Game) -> Option<&rustpg_engine::state::Companion> {
    game.world.companions.iter().find(|c| c.name == "kit")
}

#[test]
fn joining_and_leaving_fire_once_each_and_give_xp_levels_the_member() {
    if !crate::common::start("party_join::joining_and_leaving_fire_once_each_and_give_xp_levels_the_member", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_join");
    let mut game = room(&tmp);
    // Joined by a script: once.
    game.console_command(r#"follow("kit")"#);
    assert!(until(&mut game, 30, |g| var(g, "joined") == 1), "Joined the party fired: {:?}", game.world.vars);
    frames(&mut game, 10);
    assert_eq!((var(&game, "joined"), var(&game, "left")), (1, 0), "once, and no leave");
    // Its level and experience count from the join, at the hero's level (0.44: a level 1 member joining the level 3
    // hero is given exactly the least experience of level 3): xp("kit") reads them.
    let k = kit(&game).expect("Kit is a party member");
    assert_eq!((k.sheet.level, k.sheet.xp), (3, 900), "a level 1 member joins at the hero's level 3");
    game.console_command(r#"set_var("kit_xp", xp("kit")); set_var("nobody_xp", xp("nobody")); set_var("l3", xp_for_level(3))"#);
    frames(&mut game, 2);
    assert_eq!((var(&game, "kit_xp"), var(&game, "nobody_xp"), var(&game, "l3")), (900, -1, 900));
    // Her choices wait in the level-up window (a fighter's level 3: the subclass).
    let waiting: Vec<u32> = game.world.levelups.iter().filter(|p| p.who != "player").map(|p| p.level).collect();
    assert!(waiting.contains(&3), "Kit's level 3 waits: {waiting:?}");
    // give_xp(amount, target): Kit to level 4, the hero's experience as it was.
    game.console_command(r#"give_xp(xp_for_level(4) - xp("kit"), "kit")"#);
    assert!(until(&mut game, 30, |g| kit(g).is_some_and(|k| k.sheet.level == 4)), "Kit at level 4: {:?}", kit(&game).map(|k| (k.sheet.level, k.sheet.xp)));
    assert_eq!(kit(&game).unwrap().sheet.xp, 2700);
    assert_eq!((game.world.hero.xp, game.world.hero.level), (900, 3), "the hero's experience is untouched");
    // (Her choices made with the first options, as the window's Done: the window open would hold the events back.)
    while !game.world.levelups.is_empty() {
        let who = game.world.levelups[0].who.clone();
        assert!(game.levelup_command("").starts_with(&who));
    }
    // Someone who is no party member gets nothing.
    game.console_command(r#"give_xp(500, "nobody")"#);
    frames(&mut game, 5);
    assert_eq!((game.world.hero.xp, kit(&game).unwrap().sheet.xp), (900, 2700));
    // Saved and loaded with the party together: nothing fires.
    game.save_game("joined").expect("saved");
    game.load_game("joined").expect("loaded");
    assert!(until(&mut game, 200, |g| field(g, "companions").contains("kit:")), "loaded, Kit still follows: {}", game.status());
    frames(&mut game, 20);
    assert_eq!((var(&game, "joined"), var(&game, "left")), (1, 0), "a loaded game fires neither");
    // Left by a script: once.
    game.console_command(r#"stop_following("kit")"#);
    assert!(until(&mut game, 30, |g| var(g, "left") == 1), "Left the party fired: {:?} companions={}", game.world.vars, field(&game, "companions"));
    frames(&mut game, 10);
    assert_eq!((var(&game, "joined"), var(&game, "left")), (1, 1));
    assert!(kit(&game).is_none());
    // Again (`follow()` is the *Companion* action): once each.
    game.console_command(r#"follow("kit")"#);
    assert!(until(&mut game, 30, |g| var(g, "joined") == 2), "joined again: {:?}", game.world.vars);
    game.console_command(r#"stop_following("kit")"#);
    assert!(until(&mut game, 30, |g| var(g, "left") == 2), "left again: {:?}", game.world.vars);
    frames(&mut game, 10);
    assert_eq!((var(&game, "joined"), var(&game, "left")), (2, 2));
}
