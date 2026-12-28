//! A game written in German (`ProjectConfig.language` is `de`) shows the runtime's own texts in
//! German when it starts in its own language: `set_language` dropped every translation for the
//! game's own language, so its menus, HUD and windows were English beside its German content. On a
//! scratch copy of the example, said to be written in German and offering nothing else.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

#[test]
fn a_game_written_in_german_has_german_menus() {
    if !crate::common::start("own_language::a_game_written_in_german_has_german_menus", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("own_language");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut project = Project::load(&root).expect("the example loads");
    project.config.language = "de".into();
    project.config.languages.clear();
    let mut game = Game::new(project, StartOptions { title: false, ..Default::default() }).expect("the game starts");
    // (What the test asks the engine for itself, a text in its language, is this game's.)
    let _in = game.put_in_place();
    frames(&mut game, 2);
    assert_eq!(field(&game, "lang"), "de");
    // The runtime's texts in the game's language, its units metric.
    assert_eq!(rustpg_engine::lang::tr_ui("Save game"), "Spiel speichern");
    assert!(field(&game, "units").starts_with("metric:"), "{}", field(&game, "units"));
    // Its content stays as written: the example's German file (a translation from English) is
    // no translation of a game written in German.
    assert_eq!(rustpg_engine::lang::tr("Apple"), "Apple");
    // Switching to the game's own language again (the Options menu) keeps them German.
    game.set_language("de");
    assert_eq!(rustpg_engine::lang::tr_ui("Save game"), "Spiel speichern");
}
