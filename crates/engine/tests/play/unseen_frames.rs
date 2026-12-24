//! Frames nobody sees (`gfx::set_unseen`, how `common::frames` lets time pass): the screen's picture is left as it was, a
//! picture of its own (a render target, kept beyond the frame) is drawn as ever, and the next frame seen is whole.

use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::*;

// (Whole channels: nothing to round.)
const R: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const G: Color = Color::new(0.0, 1.0, 0.0, 1.0);
const B: Color = Color::new(0.0, 0.0, 1.0, 1.0);

/// A frame: the target filled with `own`, the screen with `screen`.
fn frame(target: &RenderTarget, own: Color, screen: Color) {
    gfx::begin_frame();
    set_camera(&Camera2D { render_target: Some(target.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, 16.0, 16.0)) });
    clear_background(own);
    set_default_camera();
    clear_background(screen);
    draw_rectangle(0.0, 0.0, 320.0, 90.0, screen);
    gfx::end_frame();
}

fn middle(i: &Image) -> [u8; 3] {
    let c: [u8; 4] = i.get_pixel(i.width as u32 / 2, i.height as u32 / 2).into();
    [c[0], c[1], c[2]]
}

#[test]
fn an_unseen_frame_leaves_the_screen_and_draws_the_targets() {
    if !crate::common::start("unseen_frames::an_unseen_frame_leaves_the_screen_and_draws_the_targets", 320, 180, 1.0 / 60.0) {
        return;
    }
    let target = render_target(16, 16);
    frame(&target, R, R);
    assert_eq!(middle(&crate::common::picture()), [255, 0, 0]);
    gfx::set_unseen(true);
    frame(&target, G, B);
    assert_eq!(middle(&get_screen_data()), [255, 0, 0], "the screen of an unseen frame");
    assert_eq!(middle(&target.texture.get_texture_data()), [0, 255, 0], "the target drawn in it");
    gfx::set_unseen(false);
    frame(&target, R, B);
    assert_eq!(middle(&crate::common::picture()), [0, 0, 255], "the next frame seen");
}
