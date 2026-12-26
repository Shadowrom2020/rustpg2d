//! The last pass over the world's picture (before the HUD and the windows): a light colour grade
//! and a slight vignette, as the look study decided (2026-12-01: variant A with variant C's
//! grade). The screen is copied ([`gfx::screen_copy`]) and drawn back through [`SHADER`].

use gfx::prelude::*;

/// A gentle S-curve on the middle tones, the lights a little warmer and the shadows a little
/// cooler, a touch more colour, and the corners darker.
const SHADER: &str = include_str!("shaders/grade.wgsl");

/// The grade's shader (made when first used; `None` when it didn't compile: the picture stays as
/// it is).
#[derive(Default)]
pub struct Grade {
    material: Option<Material>,
    failed: bool,
}

impl Grade {
    pub fn new() -> Self {
        Self::default()
    }

    /// Grades what is on the screen now (call after the world, its light and weather, before the
    /// HUD); the default camera is set afterwards.
    pub fn apply(&mut self) {
        if gfx::unseen() {
            return;
        }
        if self.material.is_none() && !self.failed {
            match load_material(ShaderSource::Wgsl { source: SHADER }, MaterialParams { uniforms: vec![UniformDesc::new("Aspect", UniformType::Float1)], ..Default::default() }) {
                Ok(m) => self.material = Some(m),
                Err(e) => {
                    crate::say!(Render, "colour grade shader: {e}");
                    self.failed = true;
                }
            }
        }
        let Some(m) = &self.material else { return };
        let picture = gfx::screen_copy();
        set_default_camera();
        let (w, h) = (screen_width(), screen_height());
        m.set_uniform("Aspect", h / w.max(1.0));
        gl_use_material(m);
        draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        gl_use_default_material();
    }
}
