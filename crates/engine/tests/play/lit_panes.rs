//! Lit windows fade with their house: at night a building's windows are lit from inside (a pane
//! drawn over each window in the world, and again over the light map where it shows). When the
//! hero stands in the shop's doorway the house fades to show them, and its panes must fade with
//! it: they stayed at about half their light, bright squares on a house one could see through.
//! The pane's mark in the screen's alpha started from what the faded house had left there, less
//! than full (`Assets::draw_lit_windows`, `render::lighting::pane_mark`).

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::Vec2;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// The shop's door on the village map (its portal's tile is 58,26), in world pixels.
const DOOR: (f32, f32) = (58.5 * 32.0, 26.5 * 32.0);

/// How see-through a building is while it covers the hero (`runtime::COVER_ALPHA`).
const COVER_ALPHA: f32 = 0.35;

#[test]
fn a_lit_pane_fades_with_its_house() {
    if !crate::common::start("lit_panes::a_lit_pane_fades_with_its_house", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("lit_panes");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");
    std::fs::create_dir_all(root.join("saves")).unwrap();

    // The shop's lit panes: the village's windows on walls the view shows, near its door.
    let project = Project::load(&root).expect("the example loads");
    let map = rustpg2d_engine::map::io::load(&root.join("maps/village.map")).expect("the village loads");
    let panes: Vec<[Vec2; 4]> = rustpg2d_engine::building::map_glows(&map, &project.db, |_| true)
        .into_iter()
        .filter_map(|(_, pane)| pane.map(|(corners, _)| corners))
        .filter(|c| c.iter().all(|p| p.distance(Vec2::new(DOOR.0, DOOR.1)) < 4.0 * 32.0))
        .collect();
    assert!(panes.len() >= 2, "the shop's windows beside its door: {panes:?}");

    // The hero in the doorway (the house fades) and a step in front of it (it doesn't), each at
    // 22:00 (the windows lit) and at 2:00 (as dark a night, the windows dark): the light a pane
    // gives is the difference.
    let mut game: Option<Game> = None;
    let mut light = Vec::new();
    for (place, feet_y, fades) in [("doorway", 863.0, true), ("front", 870.0, false)] {
        let mut lum = Vec::new();
        for hour in [22.0, 2.0] {
            let slot = format!("{place}_{hour}");
            let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"village\", player_pos: ({:.1}, {feet_y:.1}), player_facing: Up, hour: {hour:.1})", DOOR.0);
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
            // (The house fades in a quarter of a second. The shop is drawn whole at 1280 x 720 only.)
            frames(game, 30);
            assert_eq!(field(game, "map"), "village");
            let cover = field(game, "cover");
            assert_eq!(cover != "0", fades, "{place}: cover={cover}");
            lum.push(panes_light(game, &panes));
        }
        // (Per pane: lit at 22:00 less dark at 2:00.)
        let given: Vec<f32> = lum[0].iter().zip(&lum[1]).map(|(lit, dark)| lit - dark).collect();
        eprintln!("[lit_panes] {place}: lit {:?} dark {:?} given {given:?}", lum[0], lum[1]);
        light.push(given);
    }
    for (k, (faded, whole)) in light[0].iter().zip(&light[1]).enumerate() {
        assert!(*whole > 60.0, "pane {k}: lit from inside in front of the house: {whole:.1}");
        // As see-through as its house: the pane's light at the house's share (the panes stayed at
        // about half, 0.5, before).
        let share = faded / whole;
        eprintln!("[lit_panes] pane {k}: {share:.3} of its light on the faded house (the house: {COVER_ALPHA})");
        assert!((share - COVER_ALPHA).abs() < 0.08, "pane {k}: {share:.3} of its light on the faded house, which shows {COVER_ALPHA} of itself");
    }
}

/// Each pane's mean brightness (0..255) on the screen now: the middle half of its box.
fn panes_light(game: &Game, panes: &[[Vec2; 4]]) -> Vec<f32> {
    // The screen comes bottom row first.
    let shot = gfx::texture::get_screen_data();
    let (w, h) = (shot.width as usize, shot.height as usize);
    let ts = 32.0;
    panes
        .iter()
        .map(|corners| {
            let seen: Vec<Vec2> = corners.iter().map(|c| game.tile_to_screen(c.x / ts - 0.5, c.y / ts - 0.5)).collect();
            let (lo, hi) = seen.iter().fold((seen[0], seen[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 4.0);
            let (x0, x1) = ((mid.x - half.x).round().max(0.0) as usize, ((mid.x + half.x).round() as usize).min(w));
            let (y0, y1) = ((mid.y - half.y).round().max(0.0) as usize, ((mid.y + half.y).round() as usize).min(h));
            let (mut sum, mut n) = (0.0, 0);
            for y in y0..y1 {
                let row = h - 1 - y;
                for x in x0..x1 {
                    let p = &shot.bytes[(row * w + x) * 4..(row * w + x) * 4 + 3];
                    sum += 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                    n += 1;
                }
            }
            assert!(n > 0, "a pane on the screen: {seen:?}");
            sum / n as f32
        })
        .collect()
}
