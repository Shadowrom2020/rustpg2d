//! Lit windows fade with their house. At night a building's windows are lit from inside: a pane
//! is marked over each window in the world, in the screen's alpha with its strength, and the
//! light pass draws it over the darkened world where that mark says it shows
//! (`render::lighting`). When the hero stands in a doorway the house fades to show them (drawn
//! see-through, at `runtime::COVER_ALPHA`), and the pane is drawn as see-through: its strength is
//! the house's alpha. But the house's own drawing had left less than a full alpha under the pane
//! (alpha² + 1 - alpha with the usual blending), the mark started from that, and the light pass
//! lit the pane at about half its light on a house drawn at a third: bright windows on a house one
//! could see through. Here: a "house" drawn see-through, its pane at the house's strength, the
//! light pass in full darkness (so all that shows is the pane's light) and the pane's colour read
//! back: its strength's share of the lit picture.
//!
//! Once more at dusk, when the light map is no longer black: the pane was drawn twice, its colour
//! in the world (which the light map then darkened, but not to nothing) and again over the light
//! map, so a half-lit or faded pane came out brighter than its strength. The world pass only marks
//! it now, and the pane is its strength of its light over the rest of the lit world.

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

#[test]
fn a_lit_pane_is_drawn_once_at_its_strength() {
    if !crate::common::start("lit_panes::a_lit_pane_is_drawn_once_at_its_strength", 320, 180, 1.0 / 60.0) {
        return;
    }
    let picture = Texture2D::from_image(&Image::gen_image_color(8, 8, Color::new(LIT[0], LIT[1], LIT[2], 1.0)));
    let cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, 320.0, 180.0));
    let pane = LitPane { corners: [vec2(130.0, 110.0), vec2(190.0, 110.0), vec2(190.0, 70.0), vec2(130.0, 70.0)], texture: picture, uv: Rect::new(0.0, 0.0, 1.0, 1.0) };
    let mut light = LightPass::new();
    // Dusk: the world darkened to about half, warm.
    let dusk = Color::new(0.6, 0.5, 0.4, 1.0);
    // (How brightly the windows glow, how see-through the house is drawn.) Night and a whole house;
    // the windows half lit at dusk; the house faded; both.
    for (glow, fade) in [(1.0, 1.0), (0.5, 1.0), (1.0, 0.6), (0.5, 0.35)] {
        let strength: f32 = glow * fade;
        gfx::begin_frame();
        set_camera(&cam);
        clear_background(Color::new(0.1, 0.2, 0.1, 1.0));
        // A dark wall: the pane counted twice put its light where the lit wall belongs, which is
        // plain against a wall far darker than it.
        draw_rectangle(100.0, 50.0, 120.0, 80.0, Color::new(0.25, 0.22, 0.2, fade));
        pane.draw_marked(strength);
        light.draw_with_panes(&cam, dusk, &[], std::slice::from_ref(&pane), 32.0, 0.0);
        let shot = gfx::texture::get_screen_data();
        gfx::end_frame();
        let at = |x: usize, y: usize| {
            let i = ((shot.height as usize - 1 - y) * shot.width as usize + x) * 4;
            [0, 1, 2].map(|c| shot.bytes[i + c] as f32 / 255.0)
        };
        let seen = at(160, 90);
        // The lit wall beside the pane is what lies behind it, lit as the rest of the world.
        let beside = at(110, 60);
        eprintln!("[lit_panes] at dusk, windows at {glow}, house at {fade}: the pane {seen:?}, the wall beside it {beside:?}");
        for (c, ((got, lit), behind)) in seen.iter().zip(LIT).zip(beside).enumerate() {
            let want = strength * lit + (1.0 - strength) * behind;
            assert!((got - want).abs() < 0.03, "windows at {glow}, house at {fade}: the pane's channel {c} is {got:.3}, not {want:.3} = {strength} of its light over the lit wall ({seen:?})");
        }
    }
}
