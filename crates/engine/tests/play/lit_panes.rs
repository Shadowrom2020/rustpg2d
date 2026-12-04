//! Lit windows fade with their house. At night a building's windows are lit from inside: a pane
//! is drawn over each window in the world, marking the screen's alpha with its strength, and the
//! light pass draws it again over the darkened world where that mark says it shows
//! (`render::lighting`). When the hero stands in a doorway the house fades to show them (drawn
//! see-through, at `runtime::COVER_ALPHA`), and the pane is drawn as see-through: its strength is
//! the house's alpha. But the house's own drawing had left less than a full alpha under the pane
//! (alpha² + 1 - alpha with the usual blending), the mark started from that, and the light pass
//! lit the pane at about half its light on a house drawn at a third: bright windows on a house one
//! could see through. Here: a "house" drawn see-through, its pane at the house's strength, the
//! light pass in full darkness (so all that shows is the pane's light) and the pane's colour read
//! back: its strength's share of the lit picture.

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::render::lighting::{LightPass, LitPane};

/// The lit picture: one warm colour.
const LIT: [f32; 3] = [1.0, 0.8, 0.4];

#[test]
fn a_lit_pane_is_as_see_through_as_its_house() {
    if !crate::common::start("lit_panes::a_lit_pane_is_as_see_through_as_its_house", 320, 180, 1.0 / 60.0) {
        return;
    }
    let picture = Texture2D::from_image(&Image::gen_image_color(8, 8, Color::new(LIT[0], LIT[1], LIT[2], 1.0)));
    // The world's camera: world pixels are the screen's.
    let cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, 320.0, 180.0));
    // (Corners as the light pass takes them; the picture is one colour, so their order doesn't matter.)
    let pane = LitPane { corners: [vec2(130.0, 110.0), vec2(190.0, 110.0), vec2(190.0, 70.0), vec2(130.0, 70.0)], texture: picture, uv: Rect::new(0.0, 0.0, 1.0, 1.0) };
    let mut light = LightPass::new();
    // The house drawn whole (in front of it), faded part of the way, and as faded as the cover.
    for fade in [1.0, 0.6, 0.35] {
        gfx::begin_frame();
        set_camera(&cam);
        clear_background(Color::new(0.3, 0.5, 0.3, 1.0));
        // The house's wall, as see-through as the house, then its pane at the same strength.
        draw_rectangle(100.0, 50.0, 120.0, 80.0, Color::new(0.85, 0.85, 0.8, fade));
        pane.draw_marked(fade);
        // A night without light: everything goes black but the lit pane.
        light.draw_with_panes(&cam, Color::new(0.0, 0.0, 0.0, 1.0), &[], std::slice::from_ref(&pane), 32.0, 0.0);
        let shot = gfx::texture::get_screen_data();
        gfx::end_frame();
        let at = |x: usize, y: usize| {
            // (The screen comes bottom row first.)
            let i = ((shot.height as usize - 1 - y) * shot.width as usize + x) * 4;
            [0, 1, 2].map(|c| shot.bytes[i + c] as f32 / 255.0)
        };
        let seen = at(160, 90);
        let outside = at(110, 60);
        eprintln!("[lit_panes] house at {fade}: the pane {seen:?}, the wall beside it {outside:?}");
        assert!(outside.iter().all(|c| *c < 0.02), "the wall beside the pane is dark at night: {outside:?}");
        for (c, (seen, lit)) in seen.iter().zip(LIT).enumerate() {
            assert!((seen - fade * lit).abs() < 0.03, "house at {fade}: the pane's channel {c} is {seen:.3}, {:.2} of its light, not {fade} as the house ({seen:?})", seen / lit);
        }
    }
}
