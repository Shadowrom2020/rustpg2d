//! Wild Shape by the SRD 5.2.1: the druid keeps their own hit points in the beast's shape and gains
//! temporary hit points equal to the druid level, lost before hit points, kept after the shape ends
//! and gone after a long rest (a druid of level 4 on a scratch copy of the example, a wolf known).

use rustpg_engine::classes::HeroClass;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The row of the action bar's open list whose label starts with `label` (`bar=…:open=ENTRY[0:A|1:B]`).
fn bar_row(game: &Game, label: &str) -> Option<usize> {
    // (Read from the whole status line: `field` stops at the first space, and the rows' labels have spaces.)
    let status = game.status();
    let open = status.split_once(" bar=")?.1.split_once(":open=")?.1;
    let rows = open.split_once('[')?.1.split_once(']')?.0;
    rows.split('|').find_map(|r| {
        let (k, rest) = r.trim_start_matches('>').split_once(':')?;
        rest.starts_with(label).then(|| k.parse().ok()).flatten()
    })
}

/// Wild Shape from the action bar's class actions: its row, then (taking a shape) the beast's.
fn wild_shape(game: &mut Game, beast: Option<&str>) {
    assert!(game.bar_pick_entry("class"), "the class actions: {}", field(game, "bar"));
    frames(game, 3);
    let k = bar_row(game, "Wild Shape").unwrap_or_else(|| panic!("Wild Shape in the list: {}", field(game, "bar")));
    assert!(game.bar_pick_row(k));
    frames(game, 3);
    if let Some(beast) = beast {
        let k = bar_row(game, beast).unwrap_or_else(|| panic!("{beast} in the list: {}", field(game, "bar")));
        assert!(game.bar_pick_row(k));
        frames(game, 3);
    }
}

#[test]
fn wild_shape_keeps_the_druids_hit_points_and_gives_temporary_ones() {
    if !crate::common::start("wild_shape::wild_shape_keeps_the_druids_hit_points_and_gives_temporary_ones", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("wild-shape");
    example_copy(&tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "druid".into(), ..Default::default() });
    hero.level = 4;
    hero.stats = Some(StatBlock { abilities: Abilities([10, 12, 14, 8, 16, 13]), hp: 30, ac: 10, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    for _ in 0..10 {
        if field(&game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    game.world.story.bestiary.insert("wolf".into(), 1);
    // (Hurt a little first: the shape must not heal the druid either.)
    game.console_command("hp 20");
    frames(&mut game, 2);
    let max: i32 = field(&game, "sheet").split('|').find_map(|p| p.strip_prefix("hp:")).and_then(|p| p.split('/').nth(1)).and_then(|m| m.parse().ok()).expect("the sheet's hit points");
    assert_eq!(field(&game, "temp_hp"), "0");

    // The wolf's shape: the druid's own 20 hit points of their maximum, 4 temporary ones (the level).
    wild_shape(&mut game, Some("Wolf"));
    let shape = field(&game, "shape");
    assert!(shape.starts_with(&format!("player>wolf:20/{max}:")), "own hit points in the shape: {shape}, max before {max}, sheet {}", field(&game, "sheet"));
    assert_eq!(field(&game, "temp_hp"), "4");

    // Damage takes the temporary ones first.
    game.console_command("hurt 3");
    frames(&mut game, 2);
    let temp: i32 = field(&game, "temp_hp").parse().unwrap();
    assert!(temp < 4, "the temporary hit points went first: {temp}");
    assert_eq!(game.world.hero.hp, Some(20), "the hit points are untouched while temporary ones are left");

    // Leaving the shape (Wild Shape again): the hit points stay the druid's, the temporary ones last.
    wild_shape(&mut game, None);
    assert_eq!(field(&game, "shape"), "-");
    assert_eq!(game.world.hero.hp, Some(20));
    assert_eq!(field(&game, "temp_hp"), temp.to_string());

    // A long rest ends them (and heals).
    game.console_command("long_rest()");
    assert!(until(&mut game, 600, |g| field(g, "temp_hp") == "0" && !g.fading()), "gone after a long rest: {}", field(&game, "temp_hp"));
    assert_eq!(game.world.hero.hp, Some(max));
}
