//! A party member's concentration is its own (0.45): on a scratch copy of the example in a test room, Kit (a guard) and
//! then Fenwick (the example's gnome wizard) joined. The spell Fenwick concentrates on is still his after saving and
//! loading, and his next one ends it; when Kit, who joined before him, leaves and the map changes, he is still the same
//! creature to the game (his effects' source names his runtime uid), still concentrates, and whoever joins next doesn't
//! take his concentration over.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{field, frames, until, Scratch};

/// The test rooms: the hero at 3,6 of `concroom`, Kit (`guard_f`, no class) and Fenwick (`party_wizard`) joined in that
/// order; the empty `concfar` beside it. The clock stands still.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("concroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x, y) in [("guard_f", "kit", 4, 7), ("party_wizard", "fen", 5, 6)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/concroom.map")).unwrap();
    let mut far = Map::new("concfar", 14, 10);
    far.ground.paint_rect((0.0, 0.0), (14.0 * 32.0, 10.0 * 32.0), grass);
    rustpg_engine::map::io::save(&far, &root.join("maps/concfar.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"concroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard" || c.id == "guard_f") {
        c.triggers.clear();
        if c.id == "guard_f" {
            c.class = None;
        }
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "concroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 1;
    join(&mut game, "kit");
    join(&mut game, "fen");
    game
}

/// `name` joins, its joining line read away.
fn join(game: &mut Game, name: &str) {
    game.console_command(&format!(r#"join_party("{name}")"#));
    assert!(until(game, 30, |g| g.world.companions.iter().any(|c| c.name == name)), "{name} joins: {}", game.status());
    frames(game, 4);
    for _ in 0..6 {
        if field(game, "dialog") != "true" {
            break;
        }
        inject(&[KeyCode::E], &[KeyCode::E]);
        frames(game, 1);
        inject(&[], &[]);
        frames(game, 12);
    }
    assert_eq!(field(game, "dialog"), "false", "the joining line is closed: {}", game.status());
}

/// `name`'s entry of `companions=[…]`.
fn said(game: &Game, name: &str) -> String {
    let s = game.status();
    let list = &s[s.find(" companions=[").expect("companions=") + 13..];
    list[..list.find(']').unwrap_or(list.len())].split('"').find(|s| s.starts_with(&format!("{name}:"))).unwrap_or_default().to_string()
}

/// Fenwick, walked alone, casts `spell` on himself (as from a scroll: no slot).
fn cast(game: &mut Game, spell: &str) {
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(game, 2);
    assert_eq!(game.cast_out_of_fight(spell, None, true), Ok(()), "Fenwick casts {spell}");
    frames(game, 2);
    game.walk_alone("party").expect("the party walks");
    frames(game, 2);
}

/// The sources (`SPELL@UID`) of the effects on Fenwick (his record has them once the game is saved).
fn sources(game: &mut Game) -> Vec<String> {
    game.save_game("look").expect("saved");
    game.world.companions.iter().find(|c| c.name == "fen").expect("Fenwick is a member").sheet.effects.iter().map(|a| a.source.clone()).filter(|s| s.contains('@')).collect()
}

/// The same after `map` was entered.
fn entered(game: &mut Game, map: &str) {
    assert!(until(game, 400, |g| field(g, "map") == map && !g.fading() && !said(g, "fen").is_empty()), "on {map}: {}", game.status());
    frames(game, 5);
}

/// Fenwick concentrates on Expeditious Retreat, the game is saved and loaded: he still does, and Blur, his next
/// concentration spell, ends it.
#[test]
fn a_member_still_concentrates_after_saving_and_loading() {
    if !crate::common::start("party_concentration::a_member_still_concentrates_after_saving_and_loading", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_conc_save");
    let mut game = room(&tmp);
    cast(&mut game, "expeditious-retreat");
    assert!(said(&game, "fen").contains(":conc=expeditious-retreat"), "he concentrates: {}", said(&game, "fen"));
    game.save_game("conc").expect("saved");
    game.load_game("conc").expect("the save loads");
    entered(&mut game, "concroom");
    let on = sources(&mut game);
    assert!(on.len() == 1 && on[0].starts_with("expeditious-retreat@"), "the spell goes on: {on:?}");
    assert!(said(&game, "fen").contains(":conc=expeditious-retreat"), "he still concentrates on it: {}", said(&game, "fen"));
    cast(&mut game, "blur");
    assert!(said(&game, "fen").contains(":conc=blur"), "now on Blur: {}", said(&game, "fen"));
    let on = sources(&mut game);
    assert!(on.len() == 1 && on[0].starts_with("blur@"), "the first spell ended: {on:?}");
}

/// Kit leaves and the map changes: Fenwick keeps his runtime uid and his concentration; Kit, back in the party, has
/// none; Fenwick's next spell ends his first, and his leaving ends that.
#[test]
fn a_member_stays_the_same_when_another_leaves_and_the_map_changes() {
    if !crate::common::start("party_concentration::a_member_stays_the_same_when_another_leaves_and_the_map_changes", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_conc_leave");
    let mut game = room(&tmp);
    cast(&mut game, "expeditious-retreat");
    let first = sources(&mut game);
    assert_eq!(first.len(), 1, "one spell on him: {first:?}");
    game.console_command(r#"stop_following("kit")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.len() == 1), "Kit leaves: {}", game.status());
    game.console_command("teleport concfar start");
    entered(&mut game, "concfar");
    assert!(said(&game, "fen").contains(":conc=expeditious-retreat"), "he still concentrates: {}", said(&game, "fen"));
    game.console_command("teleport concroom start");
    entered(&mut game, "concroom");
    join(&mut game, "kit");
    assert!(!said(&game, "kit").contains(":conc="), "Kit concentrates on nothing: {}", said(&game, "kit"));
    assert!(said(&game, "fen").contains(":conc=expeditious-retreat"), "Fenwick does: {}", said(&game, "fen"));
    cast(&mut game, "blur");
    let now = sources(&mut game);
    assert_eq!(now.len(), 1, "the first spell ended: {now:?}");
    assert_eq!(first[0].split('@').nth(1), now[0].split('@').nth(1), "the same runtime uid: {first:?} {now:?}");
    // Fenwick leaves: what his spell gave anyone (here the hero, put on by hand) ends with his concentration.
    let effect = game.world.companions.iter().find(|c| c.name == "fen").expect("Fenwick").sheet.effects[0].clone();
    game.world.hero.effects.push(effect);
    game.console_command(r#"stop_following("fen")"#);
    assert!(until(&mut game, 30, |g| !g.world.companions.iter().any(|c| c.name == "fen")), "Fenwick leaves: {}", game.status());
    assert!(!game.world.hero.effects.iter().any(|e| e.source.starts_with("blur@")), "his spell ended: {:?}", game.world.hero.effects);
}
