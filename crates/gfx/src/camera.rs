//! 2D and 3D camera.

use crate::{
    get_context,
    math::Rect,
    texture::RenderTarget,
    window::{screen_height, screen_width},
};
use glam::{vec2, vec3, Mat4, Vec2, Vec3};

pub trait Camera {
    fn matrix(&self) -> Mat4;
    fn depth_enabled(&self) -> bool;
    fn render_pass(&self) -> Option<RenderTarget>;
    fn viewport(&self) -> Option<(i32, i32, i32, i32)>;
}

#[derive(Debug)]
pub struct Camera2D {
    /// Rotation in degrees.
    pub rotation: f32,
    /// Scaling, should be (1.0, 1.0) by default.
    pub zoom: Vec2,
    /// Rotation and zoom origin.
    pub target: Vec2,
    /// Displacement from target.
    pub offset: Vec2,

    /// If "render_target" is set - camera will render to texture.
    ///
    /// Otherwise to the screen.
    pub render_target: Option<RenderTarget>,

    /// Part of the screen to render to.
    ///
    /// None means the whole screen.
    ///
    /// Viewport do not affect camera space, just the render position on the screen.
    ///
    /// Useful for things like splitscreen.
    pub viewport: Option<(i32, i32, i32, i32)>,
}

impl Camera2D {
    /// Will make camera space equals given rect.
    pub fn from_display_rect(rect: Rect) -> Camera2D {
        let target = vec2(rect.x + rect.w / 2., rect.y + rect.h / 2.);

        Camera2D {
            target,
            zoom: vec2(1. / rect.w * 2., -1. / rect.h * 2.),
            offset: vec2(0., 0.),
            rotation: 0.,

            render_target: None,
            viewport: None,
        }
    }
}

impl Default for Camera2D {
    fn default() -> Camera2D {
        Camera2D {
            zoom: vec2(1., 1.),
            offset: vec2(0., 0.),
            target: vec2(0., 0.),
            rotation: 0.,

            render_target: None,
            viewport: None,
        }
    }
}

impl Camera for Camera2D {
    fn matrix(&self) -> Mat4 {
        // gleaned from https://github.com/raysan5/raylib/blob/master/src/core.c#L1528

        // The camera in world-space is set by
        //   1. Move it to target
        //   2. Rotate by -rotation and scale by (1/zoom)
        //      When setting higher scale, it's more intuitive for the world to become bigger (= camera become smaller),
        //      not for the camera getting bigger, hence the invert. Same deal with rotation.
        //   3. Move it by (-offset);
        //      Offset defines target transform relative to screen, but since we're effectively "moving" screen (camera)
        //      we need to do it into opposite direction (inverse transform)

        // Having camera transform in world-space, inverse of it gives the modelview transform.
        // Since (A*B*C)' = C'*B'*A', the modelview is
        //   1. Move to offset
        //   2. Rotate and Scale
        //   3. Move by -target
        let mat_origin = Mat4::from_translation(vec3(-self.target.x, -self.target.y, 0.0));
        let mat_rotation = Mat4::from_axis_angle(vec3(0.0, 0.0, 1.0), self.rotation.to_radians());
        let invert_y = if self.render_target.is_some() {
            1.0
        } else {
            -1.0
        };
        let mat_scale = Mat4::from_scale(vec3(self.zoom.x, self.zoom.y * invert_y, 1.0));
        let mat_translation = Mat4::from_translation(vec3(self.offset.x, self.offset.y, 0.0));

        mat_translation * ((mat_scale * mat_rotation) * mat_origin)
    }

    fn depth_enabled(&self) -> bool {
        false
    }

    fn render_pass(&self) -> Option<RenderTarget> {
        self.render_target.clone()
    }

    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        self.viewport
    }
}

impl Camera2D {
    /// Returns the screen space position for a 2d camera world space position.
    ///
    /// Screen position in window space - from (0, 0) to (screen_width, screen_height()).
    /// When a viewport is set, returns coordinates within that viewport's screen region.
    pub fn world_to_screen(&self, point: Vec2) -> Vec2 {
        let dims = self
            .viewport()
            .map(|(vx, vy, vw, vh)| Rect {
                x: vx as f32,
                y: screen_height() - (vy + vh) as f32,
                w: vw as f32,
                h: vh as f32,
            })
            .unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                w: screen_width(),
                h: screen_height(),
            });

        let mat = self.matrix();
        let transform = mat.transform_point3(vec3(point.x, point.y, 0.));

        vec2(
            (transform.x / 2. + 0.5) * dims.w + dims.x,
            (0.5 - transform.y / 2.) * dims.h + dims.y,
        )
    }

    /// Returns the world space position for a 2d camera screen space position.
    ///
    /// Point is a screen space position, often mouse x and y.
    pub fn screen_to_world(&self, point: Vec2) -> Vec2 {
        let dims = self
            .viewport()
            .map(|(vx, vy, vw, vh)| Rect {
                x: vx as f32,
                y: screen_height() - (vy + vh) as f32,
                w: vw as f32,
                h: vh as f32,
            })
            .unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                w: screen_width(),
                h: screen_height(),
            });

        let point = vec2(
            (point.x - dims.x) / dims.w * 2. - 1.,
            1. - (point.y - dims.y) / dims.h * 2.,
        );
        let inv_mat = self.matrix().inverse();
        let transform = inv_mat.transform_point3(vec3(point.x, point.y, 0.));

        vec2(transform.x, transform.y)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Projection {
    Perspective,
    Orthographics,
}

#[derive(Debug)]
pub struct Camera3D {
    /// Camera position.
    pub position: Vec3,
    /// Camera target it looks-at.
    pub target: Vec3,
    /// Camera up vector (rotation over its axis).
    pub up: Vec3,
    /// Camera field-of-view aperture in Y (radians)
    /// in perspective, used as near plane width in orthographic.
    pub fovy: f32,
    /// Screen aspect ratio.
    ///
    /// By default aspect is calculated with screen_width() / screen_height() on each frame.
    pub aspect: Option<f32>,
    /// Camera projection type, perspective or orthographics.
    pub projection: Projection,

    /// If "render_target" is set - camera will render to texture.
    ///
    /// Otherwise to the screen.
    pub render_target: Option<RenderTarget>,

    /// Part of the screen to render to.
    ///
    /// None means the whole screen.
    ///
    /// Viewport do not affect camera space, just the render position on the screen.
    ///
    /// Useful for things like splitscreen.
    pub viewport: Option<(i32, i32, i32, i32)>,

    /// Camera near plane
    pub z_near: f32,
    /// Camera far plane
    pub z_far: f32,
}

impl Default for Camera3D {
    fn default() -> Camera3D {
        Camera3D {
            position: vec3(0., -10., 0.),
            target: vec3(0., 0., 0.),
            aspect: None,
            up: vec3(0., 0., 1.),
            fovy: 45.0_f32.to_radians(),
            projection: Projection::Perspective,
            render_target: None,
            viewport: None,
            z_near: 0.01,
            z_far: 10000.0,
        }
    }
}

impl Camera for Camera3D {
    fn matrix(&self) -> Mat4 {
        let (width, height) = if let Some(rt) = &self.render_target {
            (rt.texture.width(), rt.texture.height())
        } else {
            (screen_width(), screen_height())
        };
        self.matrix_at(self.aspect.unwrap_or(width / height))
    }

    fn depth_enabled(&self) -> bool {
        true
    }

    fn render_pass(&self) -> Option<RenderTarget> {
        self.render_target.clone()
    }

    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        self.viewport
    }
}

impl Camera3D {
    /// The camera's projection times its view, for a picture of this aspect (width / height).
    fn matrix_at(&self, aspect: f32) -> Mat4 {
        // (glam's right-handed view and OpenGL's projections: the old `look_at_rh`,
        // `perspective_rh_gl` and `orthographic_rh_gl`; wgpu's z range is fixed up in batch.rs.)
        let view = glam::camera::rh::view::look_at_mat4(self.position, self.target, self.up);
        match self.projection {
            Projection::Perspective => glam::camera::rh::proj::opengl::perspective(self.fovy, aspect, self.z_near, self.z_far) * view,
            Projection::Orthographics => {
                let top = self.fovy / 2.0;
                let right = top * aspect;

                glam::camera::rh::proj::opengl::orthographic(-right, right, -top, top, self.z_near, self.z_far) * view
            }
        }
    }
}

/// Set active 2D or 3D camera.
pub fn set_camera(camera: &dyn Camera) {
    let context = get_context();
    context.gl.render_target(camera.render_pass());
    context.gl.viewport(camera.viewport());
    context.gl.depth_test(camera.depth_enabled());
    context.gl.camera_matrix = Some(camera.matrix());
}

/// Reset default 2D camera mode: the screen's pixel grid.
pub fn set_default_camera() {
    let context = get_context();
    context.gl.render_target(None);
    context.gl.viewport(None);
    context.gl.depth_test(false);
    context.gl.camera_matrix = None;
}

pub(crate) struct CameraState {
    target: Option<RenderTarget>,
    depth_test: bool,
    matrix: Option<Mat4>,
}

pub fn push_camera_state() {
    let context = get_context();
    let camera_state = CameraState { target: context.gl.get_active_target(), depth_test: context.gl.is_depth_test_enabled(), matrix: context.gl.camera_matrix };
    context.camera_stack.push(camera_state);
}

pub fn pop_camera_state() {
    let context = get_context();
    if let Some(camera_state) = context.camera_stack.pop() {
        context.gl.render_target(camera_state.target);
        context.gl.depth_test(camera_state.depth_test);
        context.gl.camera_matrix = camera_state.matrix;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::screen_projection;

    /// The matrices every picture is drawn through, for fixed inputs.
    fn matrices() -> Vec<(&'static str, Mat4)> {
        let elevation = 30.0_f32.to_radians();
        let target = vec3(0.1, 0.85, 0.0);
        let back = vec3(0.0, elevation.sin(), elevation.cos());
        let figure = Camera3D { position: target + back * 50.0, target, up: Vec3::Y, fovy: 2.3, aspect: Some(0.75), projection: Projection::Orthographics, z_near: 0.1, z_far: 100.0, ..Default::default() };
        let prop = Camera3D { position: vec3(0.0, 0.0, 10.0), target: Vec3::ZERO, up: Vec3::Y, fovy: 1.7, aspect: Some(1.0), projection: Projection::Orthographics, z_near: 0.1, z_far: 50.0, ..Default::default() };
        let seen = Camera3D { position: vec3(3.0, -7.0, 5.0), target: vec3(0.5, 1.0, 0.0), fovy: 60.0_f32.to_radians(), ..Default::default() };
        let turned = Camera2D { rotation: 12.0, zoom: vec2(2.0 / 640.0, 2.0 / 360.0), target: vec2(100.0, 50.0), offset: vec2(0.1, -0.2), ..Default::default() };
        vec![
            ("screen 1280x720", screen_projection(1280.0, 720.0)),
            ("screen 1024x720", screen_projection(1024.0, 720.0)),
            ("screen 333.5x211.25", screen_projection(333.5, 211.25)),
            ("3d default", Camera3D::default().matrix_at(16.0 / 9.0)),
            ("3d perspective", seen.matrix_at(1.25)),
            ("3d figure", figure.matrix_at(0.75)),
            ("3d prop", prop.matrix_at(1.0)),
            ("2d default", Camera2D::default().matrix()),
            ("2d turned", turned.matrix()),
        ]
    }

    /// What glam 0.30's `Mat4::orthographic_rh_gl`, `perspective_rh_gl` and `look_at_rh` gave
    /// (columns, as `{:?}` prints them: the shortest text that reads back as the same bits).
    const PINNED: [(&str, [f32; 16]); 9] = [
        ("screen 1280x720", [0.0015625, 0.0, 0.0, 0.0, 0.0, -0.0027777778, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -0.0, 1.0]),
        ("screen 1024x720", [0.001953125, 0.0, 0.0, 0.0, 0.0, -0.0027777778, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -0.0, 1.0]),
        ("screen 333.5x211.25", [0.0059970017, 0.0, 0.0, 0.0, 0.0, -0.009467456, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, -1.0, 1.0, -0.0, 1.0]),
        ("3d default", [1.357995, 0.0, 0.0, 0.0, 0.0, 0.0, 1.000002, 1.0, 0.0, 2.4142134, 0.0, 0.0, 0.0, 0.0, 9.98002, 10.0]),
        ("3d perspective", [1.3225664, -0.2646763, -0.2561583, -0.2561578, 0.41330197, 0.8469642, 0.81970656, 0.8197049, 0.0, 1.4874808, -0.5123166, -0.5123156, -1.0745853, -0.7146261, 9.048003, 9.067986]),
        ("3d figure", [1.1594203, 0.0, 0.0, 0.0, 0.0, 0.7530655, -0.01001001, 0.0, 0.0, -0.4347826, -0.017337846, 0.0, -0.11594203, -0.6401062, 0.0075074434, 1.0]),
        ("3d prop", [1.1764705, 0.0, 0.0, 0.0, 0.0, 1.1764705, 0.0, 0.0, 0.0, 0.0, -0.04008016, 0.0, -0.0, -0.0, -0.60320634, 1.0]),
        ("2d default", [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
        ("2d turned", [0.0030567113, -0.001155065, 0.0, 0.0, -0.0006497241, -0.0054341536, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.17318493, 0.18721418, 0.0, 1.0]),
    ];

    /// The screen's projection and the cameras' matrices are the same, bit for bit, as before
    /// glam's view and projection constructors moved (glam 0.31 to 0.34): every picture is drawn
    /// through them. One exception: glam 0.34's perspective takes the cotangent of half the
    /// field of view as cos / sin where 0.30 took 1 / tan, which can differ in the last bit of
    /// x and y (at 60 degrees, not at 45); nothing draws in perspective (the models' cameras
    /// are orthographic), so the perspective case may be one unit in the last place off.
    #[test]
    fn matrices_stay_the_same() {
        // Units in the last place between two numbers of the same sign (0 = the same bits).
        let ulps = |a: f32, b: f32| if a.to_bits() == b.to_bits() { 0 } else if a.is_sign_negative() != b.is_sign_negative() { u32::MAX } else { a.to_bits().abs_diff(b.to_bits()) };
        let made = matrices();
        assert_eq!(made.len(), PINNED.len());
        for ((name, m), (pinned_name, pinned)) in made.iter().zip(PINNED) {
            assert_eq!(*name, pinned_name);
            let allowed = if name.starts_with("3d perspective") { 1 } else { 0 };
            let worst = m.to_cols_array().iter().zip(pinned).map(|(&a, b)| ulps(a, b)).max().unwrap();
            assert!(worst <= allowed, "{name}: {worst} units in the last place off: {:?}", m.to_cols_array());
        }
    }
}
