//! The last pass over the world's picture (before the HUD and the windows): a light colour grade
//! and a slight vignette, as the look study decided (2026-12-01: variant A with variant C's
//! grade). The screen is copied ([`gfx::screen_copy`]) and drawn back through [`SHADER`].

use gfx::prelude::*;

/// A gentle S-curve on the middle tones, the lights a little warmer and the shadows a little
/// cooler, a touch more colour, and the corners darker.
const SHADER: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = u.Projection * u.Model * vec4<f32>(v.position, 1.0);
    out.color = v.color0;
    out.uv = v.texcoord;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, in.uv);
    var rgb = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    rgb = mix(rgb, rgb * rgb * (3.0 - 2.0 * rgb), 0.2);
    let l = dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
    rgb = rgb + vec3<f32>(0.024, 0.008, -0.018) * smoothstep(0.35, 0.9, l) + vec3<f32>(-0.01, 0.0, 0.02) * (1.0 - smoothstep(0.05, 0.45, l));
    rgb = mix(vec3<f32>(l), rgb, 1.06);
    let d = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, u.Aspect);
    rgb = rgb * (1.0 - 0.2 * smoothstep(0.4, 0.95, length(d) * 1.25));
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
}
"#;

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
        if self.material.is_none() && !self.failed {
            match load_material(ShaderSource::Wgsl { source: SHADER }, MaterialParams { uniforms: vec![UniformDesc::new("Aspect", UniformType::Float1)], ..Default::default() }) {
                Ok(m) => self.material = Some(m),
                Err(e) => {
                    eprintln!("[render] colour grade shader: {e}");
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
