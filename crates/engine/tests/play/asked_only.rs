//! The game of these tests loads only what it asks for (`common::start`, `render::loading::only_asked`):
//! no model of another map, no texture nothing has drawn; what it says of a picture without having
//! decoded it is what the picture is. (That it draws the same: `headless` run with `RUSTPG_LOAD=asked`.)

use rustpg_engine::gfx::texture::Image;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example, frames};

#[test]
fn a_tests_game_loads_only_what_it_asks_for() {
    if !crate::common::start("asked_only::a_tests_game_loads_only_what_it_asks_for", 640, 360, 1.0 / 20.0) {
        return;
    }
    // (Nothing is written: the example itself.)
    let project = Project::load(&example()).expect("the example project loads");
    let start = StartOptions { map: Some("tavern".into()), spawn: Some("start".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    frames(&mut game, 5);

    let (models, defs) = (&game.assets.models, &game.project.db.models);
    let loaded = defs.iter().filter(|d| models.is_loaded(&d.id)).count();
    assert_eq!(models.loading(), 0, "no model waits to be loaded beside the frame");
    assert!(loaded > 0 && loaded * 5 < defs.len(), "the tavern's models alone: {loaded} of {}", defs.len());

    let sheets = &game.assets.sheets;
    let made = sheets.values().filter(|s| s.texture_made().is_some()).count();
    assert!(made > 0 && made * 3 < sheets.len(), "the textures drawn alone: {made} of {}", sheets.len());
    for d in &game.project.db.textures {
        let bytes = std::fs::read(game.project.path(&d.image)).expect("the texture's file");
        let image = Image::from_file_with_format(&bytes, None).expect("a picture");
        let s = &sheets[&d.id];
        assert_eq!((s.width, s.height), (image.width, image.height), "{}'s size", d.id);
    }
}
