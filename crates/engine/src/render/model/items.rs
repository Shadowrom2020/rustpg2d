//! Held items' models ([`ItemMesh`]): how one lies in a hand, on the ground ([`lying_id`]) and in its icon.

use super::*;

/// An item lying on the ground is drawn this much larger than in the hand (seen and clicked
/// more easily among the things around it), and its longest side at least [`LYING_MIN`] world
/// pixels (a ring, a coin, a key are told apart).
pub const LYING_SCALE: f32 = 1.25;

pub const LYING_MIN: f32 = 10.0;

/// Model ids of items lying on the ground start with this: `@lying:<item id>`, a still model made
/// from the item's own 3D model when it is first drawn ([`lying_id`]).
pub(super) const LYING: &str = "@lying:";

/// The model id an item with a 3D model is drawn as while it lies on the ground: give it to
/// [`Models::pose`] as a look's model.
pub fn lying_id(item: &str) -> String {
    format!("{LYING}{item}")
}

/// A held item's 3D model as read from its file: its mesh as it stands there, its texture's
/// picture and its length (shared by the owners of the same file in this process).
pub(super) struct ItemCore {
    pub(super) points: Vec<(Vec3, Vec3)>,
    pub(super) uvs: Vec<Vec2>,
    /// Its vertex colours (white without any in the file).
    pub(super) colors: Vec<[u8; 4]>,
    pub(super) indices: Vec<u16>,
    pub(super) image: Option<Image>,
    /// What of it glows ([`Model::emissive`]).
    pub(super) glow: Option<Image>,
    /// How its texture wraps ([`Model::wrap`]).
    pub(super) wrap: (Wrap, Wrap),
    /// The longest side of its bounds (model units).
    pub(super) len: f32,
    /// The spread of its points (for its automatic front).
    pub(super) cov: Mat3,
}

/// A held item's 3D model ([`ItemCore`]) and its texture, made on the main thread when first drawn.
pub(super) struct ItemMesh {
    pub(super) core: std::sync::Arc<ItemCore>,
    pub(super) texture: RefCell<Option<Texture2D>>,
}

impl std::ops::Deref for ItemMesh {
    type Target = ItemCore;
    fn deref(&self) -> &ItemCore {
        &self.core
    }
}

impl Models {
    /// Makes the still model of an item lying on the ground (`id` = [`lying_id`]) when it isn't
    /// made yet: the item's own model turned as [`crate::model::lying_rotation`] says, as large as
    /// in the hand times [`LYING_SCALE`] (at least [`LYING_MIN`] long), standing on the ground with
    /// its middle at the origin.
    /// Nothing for other ids, items without a 3D model or one that didn't load.
    pub(super) fn ensure_lying(&self, db: &Database, id: &str) {
        let Some(item) = id.strip_prefix(LYING) else { return };
        if self.lying.borrow().contains_key(id) {
            return;
        }
        let Some((spec, mesh)) = db.item(item).and_then(|d| d.model.as_ref()).and_then(|m| self.item(&m.file).map(|mesh| (m, mesh))) else { return };
        let pts: Vec<Vec3> = mesh.points.iter().map(|p| p.0).collect();
        // Along the screen, a little down to the right; standing, its front to the viewer
        // (directions before the view's turn, which `render` adds).
        let tilt = 20f32.to_radians();
        let unturn = Quat::from_rotation_y(-ISO_TURN);
        let along = unturn * vec3(tilt.cos(), 0.0, tilt.sin());
        let toward = unturn * Vec3::Z;
        let rot = crate::model::lying_rotation(Vec3::from(spec.axis), item_front(spec, mesh), spec.hold, &pts, along, toward);
        // Model units = world pixels.
        let k = (spec.size * LYING_SCALE).max(LYING_MIN) / mesh.len;
        let placed: Vec<(Vec3, Vec3)> = mesh.points.iter().map(|(p, n)| (rot * (*p * k), rot * *n)).collect();
        let (lo, hi) = placed.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        let shift = vec3(-(lo.x + hi.x) / 2.0, -lo.y, -(lo.z + hi.z) / 2.0);
        let vertices = placed.iter().zip(&mesh.uvs).zip(&mesh.colors).map(|(((p, n), uv), color)| crate::model::SkinVertex { pos: *p + shift, normal: *n, uv: *uv, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: *color }).collect();
        // (At least 4 pixels high: a frame's smallest; the drawing grows the frame to fit.)
        let height = (hi.y - lo.y).max(4.0);
        let def = ModelDef { name: item.to_string(), height, stand: height, ..ModelDef::new(id, "") };
        let mut still = Model::still(vertices, mesh.indices.clone(), mesh.image.clone());
        still.emissive = mesh.glow.clone();
        let l = loaded(&def, &Database::default(), still, None);
        self.lying.borrow_mut().insert(id.to_string(), l);
    }

    /// Whether item `item` is drawn from its 3D model while it lies on the ground (it has one,
    /// and it loaded).
    pub fn lies_in_3d(&self, db: &Database, item: &str) -> bool {
        db.item(item).and_then(|d| d.model.as_ref()).is_some_and(|m| self.item(&m.file).is_some())
    }

    /// Where item `item` lying on the ground turned to `facing` covers it (world pixels from the
    /// point it lies on: x east, y south) and how high it is; None when it isn't drawn in 3D.
    pub fn lying_size(&self, db: &Database, item: &str, facing: Facing) -> Option<(Rect, f32)> {
        let id = lying_id(item);
        self.ensure_lying(db, &id);
        let height = self.lying.borrow().get(&id)?.height;
        Some((self.ground_rect(&id, facing)?, height))
    }

    /// An inventory icon of an item's model (`size` pixels square): the model alone, turned as
    /// [`icon_rotation`] says (a weapon's handle pointing up-right like the drawn icons, a coin's
    /// face, a potion standing), lit as the game's windows light figures and outlined. Needs a
    /// graphics device.
    pub fn render_item_icon(&self, spec: &crate::defs::ItemModel, size: u32) -> Option<Image> {
        let mesh = self.item(&spec.file)?;
        let rot = icon_rotation(spec, mesh);
        let pts: Vec<(Vec3, Vec3)> = mesh.points.iter().map(|(p, n)| (rot * (*p - Vec3::from(spec.grip)), rot * *n)).collect();
        let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        let center = (lo + hi) / 2.0;
        let span = (hi.x - lo.x).max(hi.y - lo.y) * 1.12;
        let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref(), mesh.glow.as_ref(), mesh.wrap, 0)).clone();
        // (Through the scene's pass, lit as the game's windows light figures; seen from the front,
        // the file's +z toward the viewer, as an orthographic camera `span` units across.)
        let bone = Mat4::from_translation(-center) * Mat4::from_quat(rot) * Mat4::from_translation(-Vec3::from(spec.grip));
        let part = LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: Some(texture), bones: vec![bone], sway: None };
        let view = glam::camera::rh::proj::directx::orthographic(-span / 2.0, span / 2.0, -span / 2.0, span / 2.0, 0.1, 50.0) * glam::camera::rh::view::look_at_mat4(vec3(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y);
        let picture = super::super::scene3d::parts_picture(self, &[part], view, size, size)?;
        // Outlined: four dark copies a pixel aside under it.
        let out = render_target_ex(size, size, RenderTargetParams { sample_count: 1 });
        let m = premul_material(&mut self.cache.borrow_mut());
        push_camera_state();
        set_camera(&page_camera(&out));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        gl_use_material(&m);
        let sz = Some(vec2(size as f32, size as f32));
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            draw_texture_ex(&picture, dx, dy, premul(Color::new(0.15, 0.10, 0.09, 0.5)), DrawTextureParams { dest_size: sz, ..Default::default() });
        }
        draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: sz, ..Default::default() });
        gl_use_default_material();
        pop_camera_state();
        // (Premultiplied on the card; a picture file's colours aren't.)
        let mut image = out.texture.get_texture_data();
        for px in image.bytes.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                *px = [(px[0] as u32 * 255 / a).min(255) as u8, (px[1] as u32 * 255 / a).min(255) as u8, (px[2] as u32 * 255 / a).min(255) as u8, px[3]];
            }
        }
        Some(image)
    }

    /// Whether an item model file is loaded.
    pub fn has_item_model(&self, file: &str) -> bool {
        self.item(file).is_some()
    }

    /// An item model's triangles (indices into its points).
    pub fn item_indices(&self, file: &str) -> Vec<u16> {
        self.item(file).map(|m| m.indices.clone()).unwrap_or_default()
    }

    /// An item model's points (as in the file) and longest side, for the editor's estimates.
    pub fn item_points(&self, file: &str) -> Option<(Vec<Vec3>, f32)> {
        self.item(file).map(|m| (m.points.iter().map(|p| p.0).collect(), m.len))
    }
}

/// An item's model as a mesh in the pose: its hold point at `anchor`, its handle along `to_axis`
/// and its front toward `to_front`, `length` model units long; with its far end.
/// With the matrix that places the item's own model so (its bone in a live pose).
pub(super) fn placed_item_at(spec: &crate::defs::ItemModel, mesh: &ItemMesh, anchor: Vec3, to_axis: Vec3, to_front: Vec3, length: f32) -> (Mesh, Vec3, Mat4) {
    let k = length / mesh.len;
    let rot = hold_rotation(Vec3::from(spec.axis), item_front(spec, mesh), to_axis, to_front);
    let grip = Vec3::from(spec.grip);
    let bone = Mat4::from_translation(anchor) * Mat4::from_quat(rot) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-grip);
    let place = |p: Vec3| anchor + rot * ((p - grip) * k);
    let vertices: Vec<Vertex> = mesh
        .points
        .iter()
        .zip(&mesh.uvs)
        .zip(&mesh.colors)
        .map(|(((p, n), uv), color)| {
            let n = rot * *n;
            Vertex { position: place(*p), uv: *uv, color: *color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref(), mesh.glow.as_ref(), mesh.wrap, 0)).clone();
    let far = mesh.points.iter().map(|p| p.0).max_by(|a, b| (*a - grip).length_squared().total_cmp(&(*b - grip).length_squared())).unwrap_or(grip);
    (Mesh { vertices, indices: mesh.indices.clone(), texture: Some(texture) }, place(far), bone)
}

/// How an item's model is turned in its inventory icon (the camera looks along -Z, y up), by how
/// it lies on the ground ([`crate::model::how_it_lies`]): a long thing (a sword, a staff) points
/// up-right like the drawn icons, its wide side to the viewer (a long thing hung from the hand
/// hangs, one strapped on or worn on the back shows its front); a flat thing (a coin, a ring, a
/// book, a folded tunic) shows its face, tipped back a little; anything else (a potion, boots, a
/// bag) stands, turned a little and seen from a little above, like the props on the map.
fn icon_rotation(spec: &crate::defs::ItemModel, mesh: &ItemMesh) -> Quat {
    use crate::model::Lies;
    let pts: Vec<Vec3> = mesh.points.iter().map(|p| p.0).collect();
    let (lies, a, f) = crate::model::how_it_lies(Vec3::from(spec.axis), item_front(spec, mesh), spec.hold, &pts);
    let from_above = |q: Quat, turn: f32, tip: f32| Quat::from_rotation_x(tip.to_radians()) * Quat::from_rotation_y(turn.to_radians()) * q;
    match lies {
        Lies::Long(_) => {
            let diag = vec3(1.0, 1.0, 0.0).normalize();
            let (to_axis, to_front) = match spec.hold {
                HoldStyle::Grip | HoldStyle::Upright => (diag, vec3(-1.0, 1.0, 0.0).normalize()),
                HoldStyle::Hang => (-Vec3::Y, Vec3::Z),
                HoldStyle::Strap | HoldStyle::Back => (Vec3::Y, Vec3::Z),
            };
            hold_rotation(a, f, to_axis, to_front)
        }
        Lies::Flat(up) if up == a => from_above(hold_rotation(a, f, Vec3::Z, -Vec3::Y), 20.0, -35.0),
        // (A long flat thing, a fish or a knife, lies diagonally like a long one.)
        Lies::Flat(up) => {
            let handle = if spec.hold == HoldStyle::Hang { -a } else { a };
            let side = up.cross(a);
            let range = |d: Vec3| pts.iter().map(|p| p.dot(d)).fold(f32::MIN, f32::max) - pts.iter().map(|p| p.dot(d)).fold(f32::MAX, f32::min);
            let to = if range(a) > 1.4 * range(side) { vec3(1.0, 1.0, 0.0).normalize() } else { Vec3::Y };
            from_above(hold_rotation(up, handle, Vec3::Z, to), 20.0, -35.0)
        }
        Lies::Stands => from_above(hold_rotation(a, f, if spec.hold == HoldStyle::Hang { -Vec3::Y } else { Vec3::Y }, Vec3::Z), 30.0, 15.0),
    }
}

/// An item model's front: its own, else the wider side across its handle.
fn item_front(spec: &crate::defs::ItemModel, mesh: &ItemMesh) -> Vec3 {
    if spec.front != [0.0; 3] {
        Vec3::from(spec.front)
    } else {
        Vec3::from(crate::model::auto_front(spec.axis, mesh.cov))
    }
}
