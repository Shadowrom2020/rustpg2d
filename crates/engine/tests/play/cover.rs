//! The see-through cover: a 3D prop drawn in front of the hero fades while it covers them. The
//! village's bread stall reaches far beyond its hitbox (a counter row; the awning and the back
//! stand over the two rows behind it): standing there, the hero was drawn behind the stall's
//! picture and not at all on the screen, in a fight and out of it. Where a model is drawn is now
//! asked of its rendered picture and the ground it stands over (`Assets::prop_drawn_rect`,
//! `prop_ground`, `render::iso::prism_cover`).

use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, Scratch};

#[test]
fn a_stall_turns_see_through_over_the_hero_behind_it() {
    if !crate::common::start("cover::a_stall_turns_see_through_over_the_hero_behind_it", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("cover");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");

    // (Tile, where the feet are: what a fight's start and `place` give; the stall's counter is row 27,
    // its picture reaches over rows 24 to 26. Then a tile in front of it, south: nothing fades.)
    // One game, a save loaded for each place.
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let mut game: Option<Game> = None;
    for (tile, feet, fades) in [((40, 25), (1296.0, 831.0), true), ((39, 24), (1264.0, 799.0), true), ((39, 29), (1264.0, 959.0), false)] {
        // A save standing there (loading runs no *Map enter* events: the village's are quiet).
        let slot = format!("at_{}_{}", tile.0, tile.1);
        let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"village\", player_pos: ({:.1}, {:.1}), player_facing: Up, hour: 12.0)", feet.0, feet.1);
        std::fs::write(root.join("saves").join(format!("{slot}.ron")), text).unwrap();
        let game = match &mut game {
            Some(game) => {
                game.load_game(&slot).expect("the save loads");
                game
            }
            None => {
                let start = StartOptions { load: Some(root.join("saves").join(format!("{slot}.ron"))), title: false, ..Default::default() };
                game.insert(Game::new(Project::load(&root).expect("the example loads"), start).expect("the game starts"))
            }
        };
        for _ in 0..120 {
            gfx::begin_frame();
            game.frame();
            gfx::end_frame();
        }
        assert_eq!(field(game, "tile"), format!("({},{})", tile.0, tile.1));
        let cover = field(game, "cover");
        assert_eq!(cover != "0", fades, "at {tile:?}: cover={cover} (the bread stall {} fade)", if fades { "must" } else { "mustn't" });
        // (The status names what faded: the stall's definition and tile.)
        assert_eq!(cover.contains("stall"), fades, "at {tile:?}: cover={cover}");
    }
}
