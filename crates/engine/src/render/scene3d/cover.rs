//! What a model or a card covers on the screen: the box and the triangles the pointer finds it by, and how much of a figure behind it it
//! hides ([`model_cover`], [`card_cover`]: the see-through cover).

use super::*;

/// A model's still mesh's box (its own coordinates) and how it stands ([`model::StillMesh`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub(super) lo: Vec3,
    pub(super) hi: Vec3,
    pub(super) scale: f32,
    pub(super) yaw: f32,
}

impl Bounds {
    pub(super) fn of(m: &model::StillMesh) -> Option<Bounds> {
        Self::of_vertices(&m.vertices, m.scale, m.yaw)
    }

    fn of_vertices(vertices: &[Vertex], scale: f32, yaw: f32) -> Option<Bounds> {
        let mut it = vertices.iter().map(|v| v.position);
        let first = it.next()?;
        let (lo, hi) = it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
        Some(Bounds { lo, hi, scale, yaw })
    }

    /// Its eight corners where model matrix `m` puts them.
    pub(super) fn corners(&self, m: Mat4) -> [Vec3; 8] {
        let (a, b) = (self.lo, self.hi);
        [vec3(a.x, a.y, a.z), vec3(b.x, a.y, a.z), vec3(a.x, b.y, a.z), vec3(b.x, b.y, a.z), vec3(a.x, a.y, b.z), vec3(b.x, a.y, b.z), vec3(a.x, b.y, b.z), vec3(b.x, b.y, b.z)].map(|p| m.transform_point3(p))
    }
}

/// Where a model stands: at ground point `origin`, turned `yaw` (and its own turn), mirrored as a
/// decoration placed mirrored (its picture is the model with x and y swapped), at its scale.
pub(super) fn solid_matrix(origin: Vec2, yaw: f32, flip: bool, b: &Bounds) -> Mat4 {
    let mirror = if flip { Mat4::from_cols(Vec4::Z, Vec4::Y, Vec4::X, Vec4::W) } else { Mat4::IDENTITY };
    Mat4::from_translation(vec3(origin.x, 0.0, origin.y)) * mirror * Mat4::from_rotation_y(yaw + b.yaw) * Mat4::from_scale(Vec3::splat(b.scale))
}

/// A model's still mesh as the see-through cover asks about it: its box, its corners' positions
/// (its own coordinates) and its triangles.
pub(super) struct Shape {
    bounds: Bounds,
    positions: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

/// Models' shapes by id (None: no mesh) for an assets' generation.
pub(super) type Shapes = (u64, HashMap<String, Option<Rc<Shape>>>);

thread_local! {
    /// Models' shapes for the assets' generation ([`drawn_rect`], [`model_cover`]).
    pub(super) static SHAPES: RefCell<Shapes> = RefCell::new((0, HashMap::new()));
}

/// Model `id`'s shape ([`SHAPES`]).
fn shape_of(models: &model::Models, generation: u64, id: &str) -> Option<Rc<Shape>> {
    SHAPES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != generation {
            *c = (generation, HashMap::new());
        }
        c.1.entry(id.to_string())
            .or_insert_with(|| {
                let _t = crate::perf::span("model_shape");
                Shape::of(&models.still_job(id)?.make()).map(Rc::new)
            })
            .clone()
    })
}

impl Shape {
    pub(super) fn of(g: &model::StillGeometry) -> Option<Shape> {
        let bounds = Bounds::of_vertices(&g.vertices, g.scale, g.yaw)?;
        let triangles = g.indices.as_chunks::<3>().0.iter().copied().filter(|t| t.iter().all(|&i| (i as usize) < g.vertices.len())).collect();
        Some(Shape { bounds, positions: g.vertices.iter().map(|v| v.position).collect(), triangles })
    }
}

/// What 3D model `id` standing at `origin` (turned `yaw`, mirrored when `flip`) covers as the
/// scene draws it, in the coordinates of the upright camera at `feet` (as
/// [`Assets::prop_drawn_rect`](super::Assets::prop_drawn_rect) measures a rendered picture): the
/// screen rectangle round its box. None when the model has no mesh.
pub fn drawn_rect(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<Rect> {
    let b = shape_of(models, generation, id)?.bounds;
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in b.corners(solid_matrix(origin, yaw, flip, &b)) {
        let q = feet + vec2((p - f).dot(right), -(p - f).dot(up));
        (lo, hi) = (lo.min(q), hi.max(q));
    }
    Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
}

/// The top of what of model `id` is drawn (standing at `origin`, turned `yaw`, mirrored when
/// `flip`): its mesh's highest point, taken over its middle (`origin`), on the screen in the
/// coordinates of the upright camera at `feet` (as [`drawn_rect`]). Over the middle and not at the
/// highest corner on the screen: a tree's crown is cards whose outer top corners, further back and
/// so higher on the screen, are clear; its painted top is on its axis. None when the model has no mesh.
pub fn drawn_top(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<f32> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (_, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let high = shape.positions.iter().map(|p| m.transform_point3(*p).y).reduce(f32::max)?;
    Some(feet.y - (vec3(origin.x, high, origin.y) - f).dot(up))
}

/// The box the pointer finds model `id` by (standing at `origin`, turned `yaw`, mirrored when
/// `flip`), as its eight corners in the coordinates of the upright camera at `feet` (as
/// [`drawn_rect`]): what of the screen the model covers is within the convex hull of its corners,
/// tighter than the rectangle round them. None when the model has no mesh.
pub fn pick_box(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<[Vec2; 8]> {
    let b = shape_of(models, generation, id)?.bounds;
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    Some(b.corners(solid_matrix(origin, yaw, flip, &b)).map(|p| feet + vec2((p - f).dot(right), -(p - f).dot(up))))
}

/// Whether `hit` says yes to one of model `id`'s triangles as drawn (standing at `origin`, turned
/// `yaw`, mirrored when `flip`), each given by its corners in the coordinates of the upright camera
/// at `feet` (as [`drawn_rect`]): the pointer on what of the model is really drawn (an open door's
/// leaf and frame, not the floor seen through its doorway). None when the model has no mesh.
#[allow(clippy::too_many_arguments)]
pub fn mesh_hit(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2, hit: impl Fn([Vec2; 3]) -> bool) -> Option<bool> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let at: Vec<Vec2> = shape.positions.iter().map(|p| m.transform_point3(*p)).map(|p| feet + vec2((p - f).dot(right), -(p - f).dot(up))).collect();
    Some(shape.triangles.iter().any(|t| hit(t.map(|i| at[i as usize]))))
}

/// A figure the see-through cover keeps in sight: standing at ground point `feet`, `width` wide
/// and `height` high (world pixels).
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub feet: Vec2,
    pub width: f32,
    pub height: f32,
    /// A body falling or lying (a `die` clip, a corpse, someone in a bed): the box of its pose as
    /// it was drawn (world pixels, y up: [`drawn_figure`]), asked instead of the standing body.
    pub pose: Option<(Vec3, Vec3)>,
    /// How high it stands on something walked on ([`raise`]; world pixels).
    pub lift: f32,
}

/// How far a figure's front is nearer the camera than the middle of its feet (world pixels): what
/// covers it must be nearer than that.
const BODY_FRONT: f32 = 6.0;

impl Body {
    /// A standing body of `width` and `height` with its feet at `feet`.
    pub fn standing(feet: Vec2, width: f32, height: f32) -> Body {
        Body { feet, width, height, pose: None, lift: 0.0 }
    }

    /// Points over its front on a grid of 8 x 8, in the view's axes: across, up the screen, and
    /// nearness to the camera (world pixels). A pose's box: 8 x 8 over each of its faces the
    /// camera sees (its top and the two sides toward the camera), on them.
    fn points(&self) -> Vec<Vec3> {
        const N: usize = 8;
        let (right, up, back) = camera_axes();
        if let Some((lo, hi)) = self.pose {
            let at = |u: f32, v: f32, w: f32| lo + (hi - lo) * vec3(u, v, w);
            let step = |k: usize| (k as f32 + 0.5) / N as f32;
            // (The camera looks from above, from the side `back` points to.)
            let (x, z) = (if back.x > 0.0 { 1.0 } else { 0.0 }, if back.z > 0.0 { 1.0 } else { 0.0 });
            return (0..N * N)
                .flat_map(|k| {
                    let (i, j) = (step(k % N), step(k / N));
                    [at(i, 1.0, j), at(x, i, j), at(i, j, z)]
                })
                .map(|p| vec3(p.dot(right), p.dot(up), p.dot(back)))
                .collect();
        }
        let f = vec3(self.feet.x, self.lift, self.feet.y);
        (0..N * N)
            .map(|k| {
                let (i, j) = ((k % N) as f32 + 0.5, (k / N) as f32 + 0.5);
                let p = f + right * (self.width * (i / N as f32 - 0.5)) + Vec3::Y * (self.height * j / N as f32);
                vec3(p.dot(right), p.dot(up), p.dot(back) + BODY_FRONT)
            })
            .collect()
    }
}

/// How much of `body` (0 to 1) 3D model `id` standing at `origin` (turned `yaw`, mirrored when
/// `flip`) covers as the scene draws it: the share of the body's points in front of which, seen
/// from the camera, one of its triangles lies. (Its box alone also counts the air round a fence's
/// rails or beside a heap of sacks.) None when the model has no mesh.
#[allow(clippy::too_many_arguments)]
pub fn model_cover(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, body: &Body) -> Option<f32> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (right, up, back) = camera_axes();
    let to_view = |p: Vec3| {
        let w = m.transform_point3(p);
        vec3(w.dot(right), w.dot(up), w.dot(back))
    };
    let points = body.points();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &points {
        (lo, hi) = (lo.min(*p), hi.max(*p));
    }
    // (Its box first: beside the body, or all of it behind.)
    let (mut blo, mut bhi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for c in shape.bounds.corners(Mat4::IDENTITY) {
        let q = to_view(c);
        (blo, bhi) = (blo.min(q), bhi.max(q));
    }
    if bhi.x < lo.x || blo.x > hi.x || bhi.y < lo.y || blo.y > hi.y || bhi.z <= lo.z {
        return Some(0.0);
    }
    let seen: Vec<Vec3> = shape.positions.iter().map(|p| to_view(*p)).collect();
    let mut hit = vec![false; points.len()];
    for t in &shape.triangles {
        let (a, b, c) = (seen[t[0] as usize], seen[t[1] as usize], seen[t[2] as usize]);
        let (tlo, thi) = (a.min(b).min(c), a.max(b).max(c));
        if thi.x < lo.x || tlo.x > hi.x || thi.y < lo.y || tlo.y > hi.y || thi.z <= lo.z {
            continue;
        }
        let (ab, ac) = ((b - a).truncate(), (c - a).truncate());
        let den = ab.perp_dot(ac);
        if den.abs() < 1e-6 {
            continue;
        }
        for (k, p) in points.iter().enumerate() {
            if hit[k] || p.x < tlo.x || p.x > thi.x || p.y < tlo.y || p.y > thi.y || p.z >= thi.z {
                continue;
            }
            let ap = p.truncate() - a.truncate();
            let (s, r) = (ap.perp_dot(ac) / den, ab.perp_dot(ap) / den);
            if s >= 0.0 && r >= 0.0 && s + r <= 1.0 && a.z + s * (b.z - a.z) + r * (c.z - a.z) > p.z {
                hit[k] = true;
            }
        }
    }
    Some(hit.iter().filter(|h| **h).count() as f32 / points.len() as f32)
}

/// How much of `body` (0 to 1) an upright picture covers as the scene draws it ([`card`]): `src`
/// of `image` (pixels) drawn into `dest` in the coordinates of the upright camera at its anchor
/// `anchor`, mirrored when `flip`. The share of the body's points before which the picture is
/// nearer the camera (it stands [`CARD_DEPTH`] nearer than its anchor) and not clear there.
pub fn card_cover(image: &impl Opaque, src: Rect, dest: Rect, anchor: Vec2, flip: bool, body: &Body) -> f32 {
    let (right, up, back) = camera_axes();
    let a = vec3(anchor.x, 0.0, anchor.y);
    let (au, av, ad) = (a.dot(right), a.dot(up), a.dot(back));
    let points = body.points();
    let (w, h) = image.size();
    if w == 0 || h == 0 {
        return 0.0;
    }
    let (w, h) = (w as f32, h as f32);
    let hits = points
        .iter()
        .filter(|p| {
            // (The picture stands upright through its anchor: the height on it, its depth there.)
            let high = (p.y - av) / up.y;
            if ad + high * back.y + CARD_DEPTH <= p.z {
                return false;
            }
            let (fx, fy) = ((anchor.x + p.x - au - dest.x) / dest.w, (anchor.y - (p.y - av) - dest.y) / dest.h);
            if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) {
                return false;
            }
            let fx = if flip { 1.0 - fx } else { fx };
            let (x, y) = ((src.x + fx * src.w).clamp(0.0, w - 1.0), (src.y + fy * src.h).clamp(0.0, h - 1.0));
            image.opaque(x as u32, y as u32)
        })
        .count();
    hits as f32 / points.len() as f32
}

/// What [`card_cover`] asks of a picture: its size and which of its pixels are drawn (alpha over a half).
pub trait Opaque {
    /// Width and height in pixels (0 x 0 when there is nothing to ask).
    fn size(&self) -> (u32, u32);
    /// Whether pixel (x, y), inside [`Opaque::size`], is drawn.
    fn opaque(&self, x: u32, y: u32) -> bool;
}

impl Opaque for Image {
    fn size(&self) -> (u32, u32) {
        // (A picture whose bytes don't fit its size has nothing to ask.)
        if self.bytes.is_empty() || self.bytes.len() != self.width as usize * self.height as usize * 4 {
            return (0, 0);
        }
        (self.width as u32, self.height as u32)
    }
    fn opaque(&self, x: u32, y: u32) -> bool {
        self.get_pixel(x, y).a > 0.5
    }
}

/// Which pixels of a picture are drawn, a bit each: all [`card_cover`] asks of it. The game keeps
/// this in place of the picture of a sheet a prop can show once its texture is on the card (a
/// 32nd of the picture's bytes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlphaMask {
    width: u32,
    height: u32,
    bits: Vec<u64>,
}

impl AlphaMask {
    /// The mask of `image` (empty when its bytes don't fit its size).
    pub fn of(image: &Image) -> AlphaMask {
        let (width, height) = Opaque::size(image);
        let n = width as usize * height as usize;
        let mut bits = vec![0u64; n.div_ceil(64)];
        for (k, px) in image.bytes.as_chunks::<4>().0.iter().take(n).enumerate() {
            // (As `Image::get_pixel(..).a > 0.5` says it.)
            if px[3] as f32 / 255.0 > 0.5 {
                bits[k / 64] |= 1 << (k % 64);
            }
        }
        AlphaMask { width, height, bits }
    }

    /// What it holds in memory.
    pub fn bytes(&self) -> usize {
        self.bits.len() * 8
    }
}

impl Opaque for AlphaMask {
    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn opaque(&self, x: u32, y: u32) -> bool {
        let k = y as usize * self.width as usize + x as usize;
        self.bits.get(k / 64).is_some_and(|b| b & (1 << (k % 64)) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The see-through cover asks a picture what it covers: a figure behind it where it is drawn,
    /// not one in front of it, nor one beside it where the picture is clear.
    #[test]
    fn a_picture_covers_who_stands_behind_its_drawn_pixels() {
        // A 32 x 32 picture standing at (100, 100): its left half drawn, its right half clear.
        let mut image = Image::gen_image_color(32, 32, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..32 {
            for x in 0..16 {
                image.set_pixel(x, y, WHITE);
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(0.0, 0.0, 32.0, 32.0), Rect::new(84.0, 68.0, 32.0, 32.0));
        let cover = |feet: Vec2, flip: bool| card_cover(&image, src, dest, anchor, flip, &Body::standing(feet, 19.2, 48.0));
        // (The camera looks from the south-east: north-west is behind, along the view's right is beside.)
        let (right, _, _) = camera_axes();
        let beside = vec2(right.x, right.z) * 16.0;
        let behind = cover(anchor - vec2(10.0, 10.0), false);
        assert!(behind > 0.15 && behind < 1.0, "{behind}");
        assert_eq!(cover(anchor + vec2(10.0, 10.0), false), 0.0, "in front");
        assert_eq!(cover(anchor + beside, false), 0.0, "beside, where it is clear");
        assert!(cover(anchor - beside, false) > 0.15, "beside, where it is drawn: on the same row it stands in front");
        assert!(cover(anchor + beside, true) > 0.15, "mirrored");
    }

    /// A body lying on the ground is asked with its pose's own box: a street lamp's thin pole
    /// standing in its middle doesn't cover it as it would cover someone standing there (the
    /// lamp's head over their face).
    #[test]
    fn a_lying_body_is_covered_by_what_is_over_it_not_by_a_pole() {
        // A lamp 32 x 64 standing at (100, 100): its head (16 wide, 16 high) on a pole 4 wide.
        let mut image = Image::gen_image_color(32, 64, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..64 {
            for x in 0..32 {
                if (y < 16 && (8..24).contains(&x)) || (14..18).contains(&x) {
                    image.set_pixel(x, y, WHITE);
                }
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(0.0, 0.0, 32.0, 64.0), Rect::new(84.0, 36.0, 32.0, 64.0));
        let feet = anchor - vec2(4.0, 4.0);
        let standing = card_cover(&image, src, dest, anchor, false, &Body::standing(feet, 19.2, 64.0));
        let lying = Body { pose: Some((vec3(feet.x - 20.0, 0.0, feet.y - 20.0), vec3(feet.x + 20.0, 5.0, feet.y + 20.0))), ..Body::standing(feet, 19.2, 64.0) };
        let lying = card_cover(&image, src, dest, anchor, false, &lying);
        assert!(standing > 0.15, "standing behind the lamp: {standing}");
        assert!(lying > 0.0 && lying < 0.15, "lying round its pole: {lying}");
        // A wall's picture over all of it covers the lying body as well.
        let wall = Image::gen_image_color(32, 64, WHITE);
        let under = Body { pose: Some((vec3(feet.x - 10.0, 0.0, feet.y - 10.0), vec3(feet.x + 2.0, 5.0, feet.y + 2.0))), ..Body::standing(feet, 19.2, 64.0) };
        assert!(card_cover(&wall, src, Rect::new(68.0, 36.0, 64.0, 64.0), anchor, false, &under) > 0.5);
    }

    /// The game keeps a sheet's mask of drawn pixels instead of its picture: the cover it gives is
    /// the picture's, everywhere, mirrored or not, the alpha's half included.
    #[test]
    fn a_mask_covers_as_its_picture_does() {
        // 37 x 53 (no multiple of 64 pixels a row): a pattern of alphas round the half.
        let mut image = Image::gen_image_color(37, 53, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..53u32 {
            for x in 0..37u32 {
                let a = [0u8, 127, 128, 255][((x * 7 + y * 3) % 4) as usize];
                image.bytes[(y as usize * 37 + x as usize) * 4..][..4].copy_from_slice(&[200, 100, 50, a]);
            }
        }
        let mask = AlphaMask::of(&image);
        assert_eq!(mask.bytes(), (37 * 53usize).div_ceil(64) * 8);
        for y in 0..53 {
            for x in 0..37 {
                assert_eq!(mask.opaque(x, y), image.opaque(x, y), "({x}, {y})");
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(3.0, 5.0, 30.0, 44.0), Rect::new(85.0, 56.0, 30.0, 44.0));
        for dx in -20..20 {
            for dy in -20..20 {
                let body = Body::standing(anchor + vec2(dx as f32, dy as f32), 19.2, 48.0);
                for flip in [false, true] {
                    assert_eq!(card_cover(&mask, src, dest, anchor, flip, &body), card_cover(&image, src, dest, anchor, flip, &body));
                }
            }
        }
        // A picture whose bytes don't fit has nothing to ask, as before.
        let broken = Image { width: 4, height: 4, bytes: vec![255; 8] };
        assert_eq!((AlphaMask::of(&broken).size(), broken.size()), ((0, 0), (0, 0)));
    }
}
