//! Live figures drawn through the scene's pass into pictures of their own: the game's windows, the editor's thumbnails, item icons, sketches.

use super::*;

/// Draws live figure `live` (part of the way to `next`, its clip's next pose; its cloth hanging) through the scene's pass into a picture laid over `dest` (the
/// coordinates drawn in now), showing `part` of its cell (the cell's pixels) as its rendered
/// picture would have, tinted `tint`: the figures of the game's windows (portraits, the
/// creator, the character's window). The key light from the north-west, no shadows.
pub fn figure_picture(models: &model::Models, live: &model::Live, next: Option<&(Rc<model::Live>, f32)>, dest: Rect, part: Rect, tint: Color) {
    if part.w <= 0.0 || part.h <= 0.0 {
        return;
    }
    let to_screen = to_screen_now();
    let (a, b) = (to_screen(vec2(dest.x, dest.y)), to_screen(vec2(dest.right(), dest.bottom())));
    let (w, h) = ((b.x - a.x).abs().ceil().max(1.0) as u32, (b.y - a.y).abs().ceil().max(1.0) as u32);
    if w > 4096 || h > 4096 {
        return;
    }
    let vp = to_part(part) * live.to_cell() * Mat4::from_scale(Vec3::splat(1.0 / live.scale));
    let moved = moving::at_rest(live, next.map(|(n, t)| (&**n, *t)));
    let parts: Vec<model::LivePart> = live.parts.iter().zip(moved).map(|(p, bones)| model::LivePart { mesh: p.mesh.clone(), texture: p.texture.clone(), bones, sway: None, cloth: None, key: p.key }).collect();
    let Some(picture) = live_draw(models, &parts, live.scale, live.near, vp, (w, h), options().smoothing, Still::Lit) else { return };
    STATE.with(|s| {
        let s = s.borrow();
        let Some(st) = s.as_ref() else { return };
        gl_use_material(&st.composite);
        draw_texture_ex(&picture, dest.x, dest.y, model::premul(tint), DrawTextureParams { dest_size: Some(dest.size()), ..Default::default() });
        gl_use_default_material();
    });
}

/// The cell's pixels of `part` -> a picture's clip space (wgpu's depth 0..1).
fn to_part(part: Rect) -> Mat4 {
    Mat4::from_cols(vec4(2.0 / part.w, 0.0, 0.0, 0.0), vec4(0.0, -2.0 / part.h, 0.0, 0.0), vec4(0.0, 0.0, 0.5, 0.0), vec4(-1.0 - 2.0 * part.x / part.w, 1.0 + 2.0 * part.y / part.h, 0.5, 1.0))
}

/// The picture of live figure `live` showing `part` of its cell (the cell's pixels), `w` x `h`
/// pixels, drawn through the scene's pass as [`figure_picture`] draws it, smoothed by drawing it
/// twice as large: the pictures of poses (`Models::picture`: the editor's thumbnails and
/// workshops, `Models::sheet`, `bust_image`). Premultiplied; valid
/// until the next picture of the same size is drawn.
pub fn live_picture(models: &model::Models, live: &model::Live, part: Rect, w: u32, h: u32) -> Option<Texture2D> {
    if part.w <= 0.0 || part.h <= 0.0 || w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let smoothing = if w.max(h) * 2 <= 4096 { Smoothing::Super2 } else { Smoothing::None };
    let vp = to_part(part) * live.to_cell() * Mat4::from_scale(Vec3::splat(1.0 / live.scale));
    live_draw(models, &live.parts, live.scale, live.near, vp, (w, h), smoothing, Still::Lit)
}

/// Meshes `parts` (their bones in world pixels) seen through `view` (wgpu's clip space), `w` x `h`
/// pixels, lit as [`figure_picture`] lights them, without smoothing (an item's icon:
/// `Models::render_item_icon`). Premultiplied; valid until the next picture of the same size is
/// drawn.
pub fn parts_picture(models: &model::Models, parts: &[model::LivePart], view: Mat4, w: u32, h: u32) -> Option<Texture2D> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    live_draw(models, parts, 1.0, false, view, (w, h), Smoothing::None, Still::Lit)
}

/// What a picture of a live pose holds ([`live_draw`]; the scene shader's `g.time.w`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Still {
    /// Lit as the game's windows light figures.
    Lit = 0,
    /// Its colours without light.
    Colour = 1,
    /// Its normals (0..1 per axis).
    Normal = 2,
    /// Its depth (0..1: red, and the fraction of its 255ths in green).
    Depth = 3,
}

/// The pictures a sketch is made from ([`super::sketch`], `Models::still`): the colours, the
/// normals and the depth of the meshes `parts` (`scale` world pixels per unit) seen through
/// `view` (GL's depth -1..1), `w` x `h` pixels, read back from the card (rows top first).
pub fn live_stills(models: &model::Models, parts: &[model::LivePart], scale: f32, view: Mat4, w: u32, h: u32) -> Option<[Image; 3]> {
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }
    let depth = Mat4::from_cols(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 0.5, 0.0), vec4(0.0, 0.0, 0.5, 1.0));
    let vp = depth * view * Mat4::from_scale(Vec3::splat(1.0 / scale));
    let read = |what: Still| live_draw(models, parts, scale, false, vp, (w, h), Smoothing::None, what).map(|t| t.get_texture_data());
    Some([read(Still::Colour)?, read(Still::Normal)?, read(Still::Depth)?])
}

/// Draws the meshes `parts` of a live pose (`scale` world pixels per unit; `near`: the shade near
/// the ground) through the figures' scene pass with `vp` (the pose's world pixels -> clip space)
/// into a picture `size` pixels large: lit with the key light from the north-west and no shadows,
/// or as `what` says.
#[allow(clippy::too_many_arguments)]
fn live_draw(models: &model::Models, parts: &[model::LivePart], scale: f32, near: bool, vp: Mat4, size: (u32, u32), smoothing: Smoothing, what: Still) -> Option<Texture2D> {
    let (w, h) = size;
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = State::new();
        }
        let st = s.as_mut()?;
        if st.pictures.is_none() {
            st.pictures = Scene::new(SHADER).map_err(|e| crate::say!(Scene, "the figures' pass: {e}")).ok();
        }
        // The pose's space in world pixels (the shade near the ground is measured in them).
        let world = Mat4::from_scale(Vec3::splat(scale));
        let (mut bones, mut instances, mut list) = (Vec::new(), Vec::new(), Vec::new());
        for p in parts {
            let Some((mesh, _)) = st.figure_mesh(models, &p.mesh) else { continue };
            let base = (bones.len() / 3) as f32;
            for b in &p.bones {
                push_bone(&mut bones, b);
            }
            instances.push(Instance { model: cols(world), tint: [1.0; 4], extra: [near as u8 as f32, 0.0, 0.0, 0.0], skin: [base, 0.0, 0.0, 0.0] });
            list.push((mesh, p.texture.clone()));
        }
        if list.is_empty() {
            return None;
        }
        // The poses' key light (as the pose shader before 0.39 lit them).
        let key = vec3(-0.45, 0.75, 0.55).normalize();
        let globals = Globals {
            view_proj: vp.to_cols_array(),
            light: Mat4::IDENTITY.to_cols_array(),
            key: [key.x, key.y, key.z, 1.0],
            sun: [0.0, 1.0, 0.0, 0.0],
            shade: [0.0; 4],
            sky: [0.52, 0.56, 0.66, 0.0],
            earth: [0.34, 0.31, 0.28, 0.0],
            key_color: [0.78, 0.72, 0.60, 0.0],
            camera: [0.0, 0.5, 0.866, 0.0],
            time: [0.0, 0.0, 0.0, what as u8 as f32],
            ambient: [1.0, 1.0, 1.0, 0.0],
            to_ground: [[0.0; 4]; 2],
            lamps: [[0.0; 4]; 3 * LAMPS],
            water: [[0.0; 4]; 6],
            ..Globals::zero()
        };
        let draws: Vec<SceneDraw> = list.iter().enumerate().map(|(i, (m, t))| SceneDraw { mesh: m, texture: t.as_ref(), instances: i as u32..i as u32 + 1, kind: Kind::Solid, casts: false, part: None }).collect();
        let frame = SceneFrame { width: w, height: h, smoothing, shadow_size: 0, shadow_redraw: false, shadow_views: &[], globals: &globals.bytes(), instances: &instances, bones: &bones, draws: &draws, extras: &[] };
        let scene = st.pictures.as_mut()?;
        Some(scene.draw(&frame).picture)
    })
}
