//! Buildings from their measurements ([`crate::defs::PropDef::building`]): walls around the prop's
//! hitbox, a roof, doors, windows and chimneys, made into one still 3D model that the figure
//! renderer draws like any prop model ([`crate::defs::PropDef::model`]). The model's units are
//! tiles (32 world pixels): x east, y up, z south, the origin in the middle of the footprint on
//! the ground. Pictures are tiled over walls and roofs: each face is cut along the picture's
//! size, every piece showing the whole picture, so one texture atlas serves the whole building.
//!
//! No wall is quite straight: what a building's style builds onto it is added to the straight mesh ([`parts`]), then all of
//! it is bent together ([`field`]) as the place it stands at says ([`look`]). Its pictures are packed into a texture of its
//! own, or lie on a page the project's buildings share ([`atlas`]).

use crate::defs::{BuildingShape, BuildingStyleDef, Database, Ridge, RoofKind, TextureRef, WallSide};
use crate::model::{Model, SkinVertex};
use gfx::color::Color;
use gfx::math::{vec2, vec3, Rect, Vec2, Vec3};
use gfx::texture::Image;
use std::cell::RefCell;
use std::collections::HashMap;

mod atlas;
mod doorway;
mod field;
mod foot;
mod hung;
mod look;
mod parts;

pub use atlas::Pages;
use atlas::{at_density, Atlas};
use field::{natural, Field};
use look::Look;
pub use foot::WallFoot;
pub use hung::{hangs_on_wall, hung_on, HungOn};
pub use look::{seed, style_of};

/// The id a building prop's generated model has among the models.
pub const PREFIX: &str = "@building:";

/// The id of prop `prop`'s building model.
pub fn model_id(prop: &str) -> String {
    format!("{PREFIX}{prop}")
}

/// The id of the model of building prop `prop` standing at `feet` (world pixels): every place has its own, a little
/// different from the others ([`seed`]).
pub fn place_id(prop: &str, feet: Vec2) -> String {
    format!("{PREFIX}{prop}@{},{}", feet.x.round() as i32, feet.y.round() as i32)
}

/// The prop whose building model `model` is ([`model_id`], or one of its places: [`place_id`]).
pub fn prop_of(model: &str) -> Option<&str> {
    let id = model.strip_prefix(PREFIX)?;
    Some(id.rsplit_once('@').map_or(id, |(prop, _)| prop))
}

/// The place a building model is of ([`place_id`]); None for the prop's own ([`model_id`]).
pub fn place_of(model: &str) -> Option<Vec2> {
    let (x, y) = model.strip_prefix(PREFIX)?.rsplit_once('@')?.1.split_once(',')?;
    Some(vec2(x.parse::<i32>().ok()? as f32, y.parse::<i32>().ok()? as f32))
}

/// World pixels per model unit.
const U: f32 = 32.0;
/// How far doors and windows stand out of the wall (units), so they draw over it.
const PROUD: f32 = 0.03;
/// How far a round uneven building's windows stand out of its wall (units).
const PROUD_ROUND: f32 = 0.06;
/// The thickness of the boards along the roof's edges (units).
const BOARD: f32 = 0.12;

/// A picture and its size in world pixels.
pub type Picture = (Image, Vec2);

/// A generated building: its model, its height in world pixels and its windows.
pub struct Built {
    pub model: Model,
    pub height: f32,
    pub panes: Vec<Pane>,
}

/// A window of a generated building as its mesh has it (dormers' and turrets' too): what glows at night
/// ([`crate::render::Assets::draw_lit_windows`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// Its bottom left, bottom right and top left corner as seen from outside (the model's units).
    pub corners: [Vec3; 3],
    /// The way out through it.
    pub out: Vec3,
    pub picture: TextureRef,
}

/// Reads the pictures texture references show from the project's textures (files through `read`), each sheet
/// decoded once.
pub fn picture_reader<'a>(db: &'a Database, read: &'a (dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync)) -> impl Fn(&TextureRef) -> Option<Picture> + 'a {
    // The buildings' sheets decoded side by side first (painted walls and roofs are large files).
    let mut files: Vec<String> = Vec::new();
    for shape in db.props.iter().filter_map(|p| p.building.as_ref()) {
        sheet_files(db, shape, &mut files);
    }
    for style in &db.building_styles {
        files_of(db, style.pictures(), &mut files);
    }
    let decoded = crate::threads::run_side_by_side(&files, crate::threads::threads_now(), &|f: &String| decode_sheet(read, f));
    let sheets: RefCell<HashMap<String, Option<Image>>> = RefCell::new(files.into_iter().zip(decoded).collect());
    // Each picture cut out and brought to the atlas's density once, for all the buildings showing it.
    type Cut = HashMap<(String, u32, u32, u32), Option<Picture>>;
    let cut: RefCell<Cut> = RefCell::new(HashMap::new());
    move |sp: &TextureRef| {
        let key = (sp.texture.clone(), sp.frame, sp.w, sp.h);
        if let Some(p) = cut.borrow().get(&key) {
            return p.clone();
        }
        let p = (|| {
            let def = db.textures.iter().find(|s| s.id == sp.texture)?;
            let mut cache = sheets.borrow_mut();
            let img = cache.entry(def.image.clone()).or_insert_with(|| decode_sheet(read, &def.image)).as_ref()?;
            cut_picture(def, img, sp)
        })();
        cut.borrow_mut().insert(key, p.clone());
        p
    }
}

/// The sheet picture in file `file` (relative to the project) decoded, read through `read`; None
/// when it can't be read.
pub(crate) fn decode_sheet(read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync), file: &str) -> Option<Image> {
    read(file).ok().and_then(|b| Image::from_file_with_format(&b, None).ok())
}

/// The sheets building `shape` shows pictures of (their files, once each; [`picture_reader`]
/// decodes them first).
pub(crate) fn sheet_files(db: &Database, shape: &BuildingShape, files: &mut Vec<String>) {
    files_of(db, shape.pictures(), files);
    if let Some(style) = style_of(db, shape) {
        files_of(db, style.pictures(), files);
    }
}

fn files_of(db: &Database, pictures: Vec<&TextureRef>, files: &mut Vec<String>) {
    for sp in pictures.into_iter().filter(|sp| !sp.is_empty()) {
        if let Some(def) = db.textures.iter().find(|d| d.id == sp.texture).filter(|d| !files.contains(&d.image)) {
            files.push(def.image.clone());
        }
    }
}

/// Texture reference `sp`'s picture cut out of `img`, the decoded picture of its texture `def`, and brought
/// to the atlas's density; None when it lies outside the picture.
pub(crate) fn cut_picture(def: &crate::defs::TextureDef, img: &Image, sp: &TextureRef) -> Option<Picture> {
    let (fw, fh) = (def.frame_w.max(1), def.frame_h.max(1));
    let cols = (img.width as u32 / fw).max(1);
    let (cw, ch) = (sp.w.max(1), sp.h.max(1));
    let (x0, y0) = ((sp.frame % cols) * fw, (sp.frame / cols) * fh);
    let (w, h) = (cw * fw, ch * fh);
    if x0 + w > img.width as u32 || y0 + h > img.height as u32 {
        return None;
    }
    // (Row by row: the painted pictures are large.)
    let (iw, w4) = (img.width as usize, w as usize * 4);
    let mut bytes = Vec::with_capacity(w4 * h as usize);
    for y in y0 as usize..(y0 + h) as usize {
        let at = (y * iw + x0 as usize) * 4;
        bytes.extend_from_slice(&img.bytes[at..at + w4]);
    }
    let out = Image { bytes, width: w as u16, height: h as u16 };
    let scale = def.scale.max(1) as f32;
    Some(at_density((out, vec2(w as f32 / scale, h as f32 / scale))))
}

/// The triangles made so far.
#[derive(Default)]
struct Mesh {
    vertices: Vec<SkinVertex>,
    indices: Vec<u16>,
}

impl Mesh {
    fn push(&mut self, pts: &[(Vec3, Vec2)], n: Vec3) {
        if pts.len() < 3 || self.vertices.len() + pts.len() > u16::MAX as usize {
            return;
        }
        let base = self.vertices.len() as u16;
        for (p, uv) in pts {
            self.vertices.push(SkinVertex { pos: *p, normal: n, uv: *uv, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: crate::model::WHITE });
        }
        for k in 1..pts.len() as u16 - 1 {
            self.indices.extend([base, base + k, base + k + 1]);
        }
    }

    /// [`Mesh::push`] with a normal of its own at each corner (curved walls and roofs, shaded
    /// smooth).
    fn push_each(&mut self, pts: &[(Vec3, Vec2, Vec3)]) {
        if pts.len() < 3 || self.vertices.len() + pts.len() > u16::MAX as usize {
            return;
        }
        let base = self.vertices.len() as u16;
        for (p, uv, n) in pts {
            self.vertices.push(SkinVertex { pos: *p, normal: *n, uv: *uv, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: crate::model::WHITE });
        }
        for k in 1..pts.len() as u16 - 1 {
            self.indices.extend([base, base + k, base + k + 1]);
        }
    }
}

impl Mesh {
    /// This mesh and `other` after it (left out when the two are too many vertices for one).
    fn with(mut self, other: Mesh) -> Mesh {
        let base = self.vertices.len();
        if base + other.vertices.len() <= u16::MAX as usize {
            self.vertices.extend(other.vertices);
            self.indices.extend(other.indices.into_iter().map(|i| i + base as u16));
        }
        self
    }
}

/// The polygon `poly` (2D, convex) cut to the rectangle `lo`..`hi` (Sutherland-Hodgman).
fn clip(poly: &[Vec2], lo: Vec2, hi: Vec2) -> Vec<Vec2> {
    let mut out = poly.to_vec();
    let planes: [(Vec2, f32); 4] = [(vec2(1.0, 0.0), lo.x), (vec2(-1.0, 0.0), -hi.x), (vec2(0.0, 1.0), lo.y), (vec2(0.0, -1.0), -hi.y)];
    for (n, d) in planes {
        let inp = std::mem::take(&mut out);
        for i in 0..inp.len() {
            let (a, b) = (inp[i], inp[(i + 1) % inp.len()]);
            let (da, db) = (a.dot(n) - d, b.dot(n) - d);
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                out.push(a + (b - a) * (da / (da - db)));
            }
        }
        if out.len() < 3 {
            return vec![];
        }
    }
    out
}

/// A face's normal from its first three corners, turned outward: up for roofs, away from the
/// building's middle line for walls.
fn outward(poly: &[Vec3]) -> Vec3 {
    let mut n = (poly[1] - poly[0]).cross(poly[2] - poly[0]).normalize_or_zero();
    if n.y.abs() > 0.05 {
        if n.y < 0.0 {
            n = -n;
        }
    } else {
        let mid = poly.iter().fold(Vec3::ZERO, |a, p| a + *p) / poly.len() as f32;
        if n.dot(vec3(mid.x, 0.0, mid.z)) < 0.0 {
            n = -n;
        }
    }
    n
}

struct Builder<'a> {
    mesh: Mesh,
    atlas: &'a Atlas,
    /// Faces inside a joined building, made last: they cast no shadow (that one's covers it).
    late: Vec<(Vec<Vec3>, Vec3, usize)>,
    /// The cell of the first opening.
    openings: usize,
    /// What stays flat when the walls bend: doors and windows ([`Builder::set_rigid`]).
    rigid: Vec<Rigid>,
    panes: Vec<Pane>,
}

/// A door or window on the straight building: its corners round it from the bottom left as seen from outside, its cell, and
/// its picture when it glows at night.
struct Rigid {
    p: [Vec3; 4],
    n: Vec3,
    cell: usize,
    lit: Option<TextureRef>,
    /// Set into the wall ([`doorway`]).
    set_in: bool,
}

/// How far a door or window stands out of an uneven wall at least (units); further where the wall bulges behind it
/// ([`Rigid::over`]).
const PROUD_UNEVEN: f32 = 0.05;

impl Rigid {
    /// How far the wall `f` bends stands out along `n` before the flat opening with corners `p`, at the most (units).
    fn over(&self, f: &Field, p: &[Vec3; 4], n: Vec3) -> f32 {
        let mut most = 0.0f32;
        // (A little beyond its edges too: the wall there may bend in before it.)
        for (i, j) in (-1..=9).flat_map(|i| (-1..=9).map(move |j| (i, j))) {
            let (u, v) = (i as f32 / 8.0, j as f32 / 8.0);
            let on = |c: &[Vec3; 4]| c[0] + (c[1] - c[0]) * u + (c[3] - c[0]) * v;
            most = most.max((f.at(on(&self.p)) - on(p)).dot(n));
        }
        most
    }
}

impl<'a> Builder<'a> {
    fn new(atlas: &'a Atlas, openings: usize) -> Builder<'a> {
        Builder { mesh: Mesh::default(), atlas, late: Vec::new(), openings, rigid: Vec::new(), panes: Vec::new() }
    }

    /// Puts the doors and windows where `field` moves their corners, each flat, and notes the panes that glow.
    fn set_rigid(&mut self, field: Option<&Field>) {
        for r in std::mem::take(&mut self.rigid) {
            let (p, n) = match field {
                None => (r.p.map(|p| p + r.n * PROUD), r.n),
                Some(_) if r.set_in => (r.p.map(|p| p - r.n * doorway::DEEP), r.n),
                Some(f) => {
                    let p = r.p.map(|p| f.at(p));
                    // (Flat and with straight sides, about the same middle.)
                    let (mid, across, up) = ((p[0] + p[1] + p[2] + p[3]) / 4.0, (p[1] - p[0] + p[2] - p[3]) / 4.0, (p[3] - p[0] + p[2] - p[1]) / 4.0);
                    let p = [mid - across - up, mid + across - up, mid + across + up, mid - across + up];
                    let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
                    let n = if n.dot(r.n) < 0.0 { -n } else { n };
                    let out = PROUD_UNEVEN + r.over(f, &p, n);
                    (p.map(|p| p + n * out), n)
                }
            };
            let uv = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)].map(|f| self.atlas.uv(r.cell, f));
            self.mesh.push(&[(p[0], uv[0]), (p[1], uv[1]), (p[2], uv[2]), (p[3], uv[3])], n);
            if let Some(picture) = r.lit {
                self.panes.push(Pane { corners: [p[0], p[1], p[3]], out: n, picture });
            }
        }
    }

    /// [`Builder::tiled`], or kept for the end when `hidden` (inside a joined building).
    fn face(&mut self, poly: &[Vec3], origin: Vec3, cell: usize, hidden: bool) {
        if hidden {
            self.late.push((poly.to_vec(), origin, cell));
        } else {
            self.tiled(poly, origin, cell);
        }
    }

    /// Face `poly` (convex, flat) tiled with cell `cell`: the picture upright along the face (up
    /// the slope on roofs, north on flat ones), tiles counted from `origin`.
    fn tiled(&mut self, poly: &[Vec3], origin: Vec3, cell: usize) {
        let n = outward(poly);
        let up = if n.y.abs() > 0.999 { vec3(0.0, 0.0, -1.0) } else { (Vec3::Y - n * n.y).normalize() };
        let right = up.cross(n);
        let size = self.atlas.cells[cell].1;
        let flat: Vec<Vec2> = poly.iter().map(|p| vec2((*p - origin).dot(right), (*p - origin).dot(up))).collect();
        let (lo, hi) = flat.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let (i0, i1) = ((lo.x / size.x).floor() as i32, (hi.x / size.x).ceil() as i32);
        let (j0, j1) = ((lo.y / size.y).floor() as i32, (hi.y / size.y).ceil() as i32);
        for j in j0..j1 {
            for i in i0..i1 {
                let (a, b) = (vec2(i as f32 * size.x, j as f32 * size.y), vec2((i + 1) as f32 * size.x, (j + 1) as f32 * size.y));
                let piece = clip(&flat, a, b);
                let pts: Vec<(Vec3, Vec2)> = piece.iter().map(|q| (origin + right * q.x + up * q.y, self.atlas.uv(cell, (*q - a) / size))).collect();
                self.mesh.push(&pts, n);
            }
        }
    }

}

/// A roof's measures (units): its kind, whether the ridge runs along x, the footprint, the eaves'
/// height and the pitch.
struct Roof {
    kind: RoofKind,
    along_x: bool,
    w: f32,
    d: f32,
    h: f32,
    k: f32,
    /// The overhang (a cone's or a dome's eaves reach that far past the round walls).
    o: f32,
}

/// The roof's height (units) over point (x, z), for chimneys and the walls under it.
fn roof_y(r: &Roof, x: f32, z: f32) -> f32 {
    let (kind, h, k) = (r.kind, r.h, r.k);
    let (a, b, la, lb) = if r.along_x { (x, z, r.w / 2.0, r.d / 2.0) } else { (z, x, r.d / 2.0, r.w / 2.0) };
    match kind {
        RoofKind::Gable => h + k * (lb - b.abs()),
        RoofKind::Hip => h + k * (lb - b.abs()).min(la - a.abs()),
        RoofKind::Shed => h + k * (lb - b),
        RoofKind::Flat => h,
        // (Round: `f` from 0 in the middle to 1 at the eaves, the ellipse grown by the overhang.)
        RoofKind::Cone | RoofKind::Dome => {
            let f = (x / (r.w / 2.0 + r.o)).hypot(z / (r.d / 2.0 + r.o));
            let rise = k * r.w.min(r.d) / 2.0;
            if kind == RoofKind::Cone {
                h + rise - f * (rise + k * r.o)
            } else {
                h + rise * (1.0 - f * f).max(0.0).sqrt()
            }
        }
    }
}

/// The roof building `shape` gets: a round one a cone for the kinds that need corners (gable, hip,
/// shed), a box one a hip for the round kinds (cone, dome); a flat roof on either.
pub fn roof_of(shape: &BuildingShape) -> RoofKind {
    match (shape.round, shape.roof) {
        (true, RoofKind::Gable | RoofKind::Hip | RoofKind::Shed) => RoofKind::Cone,
        (false, RoofKind::Cone | RoofKind::Dome) => RoofKind::Hip,
        (_, kind) => kind,
    }
}

/// Builds the model of a straight building with footprint `hitbox` (world pixels: width, depth), its
/// pictures through `picture`. Without the buildings it is joined to: see [`build_joined`].
#[cfg(test)]
pub fn build(shape: &BuildingShape, hitbox: [f32; 2], picture: &dyn Fn(&TextureRef) -> Option<Picture>) -> Built {
    build_joined(shape, hitbox, None, 0, picture, &|_| None)
}

/// A building prop's shape and footprint, by id (for [`BuildingShape::joins`]).
pub type Neighbours<'a> = dyn Fn(&str) -> Option<(BuildingShape, [f32; 2])> + 'a;

/// Builds the model of a building with footprint `hitbox` (world pixels: width, depth) in style `style`, as `seed` (its
/// place: [`seed`]) says, its pictures through `picture`; with the buildings it is joined to, found through `others`: its
/// roof runs on into theirs where they meet (the scene's depth buffer hides what of it lies inside the other).
pub fn build_joined(shape: &BuildingShape, hitbox: [f32; 2], style: Option<&BuildingStyleDef>, seed: u32, picture: &dyn Fn(&TextureRef) -> Option<Picture>, others: &Neighbours) -> Built {
    let look = Look::of(shape, hitbox, style, seed);
    let mut atlas = Atlas::pack(&look.pictures(shape).0, picture);
    let image = atlas.image.take();
    let mut built = shaped(shape, hitbox, &look, &atlas, others);
    built.model.texture = image;
    built
}

/// [`build_joined`] with its pictures on page `page` of `pages`: the model has no texture of its own.
pub fn build_on_page(shape: &BuildingShape, hitbox: [f32; 2], style: Option<&BuildingStyleDef>, seed: u32, pages: &Pages, page: usize, others: &Neighbours) -> Built {
    let look = Look::of(shape, hitbox, style, seed);
    shaped(shape, hitbox, &look, &pages.atlas(page, &look.pictures(shape).0), others)
}

fn shaped(shape: &BuildingShape, hitbox: [f32; 2], look: &Look, atlas: &Atlas, others: &Neighbours) -> Built {
    // (A round building joins nothing: its roof has no ridge to run on.)
    if shape.is_room() {
        let (Mesh { vertices, indices }, height, parts) = room_geometry(shape, hitbox, atlas);
        let mut model = Model::still(vertices, indices, None);
        model.parts = parts;
        return Built { model, height, panes: Vec::new() };
    }
    let (b, height) = if shape.round { round_geometry(shape, hitbox, look, atlas) } else { geometry(shape, hitbox, look, atlas, roof_ends(shape, hitbox, others)) };
    Built { model: Model::still(b.mesh.vertices, b.mesh.indices, None), height, panes: b.panes }
}

/// How far a roof reaches past the walls at one end of its ridge (world pixels), and across
/// what span of its footprint's middle line (into a joined building: no wider than that one).
#[derive(Clone, Copy, Debug)]
struct End {
    reach: f32,
    joined: bool,
    across: (f32, f32),
}

/// The roof's ends at the low and high end of its ridge: the overhang, or on into a joined
/// building that end touches until it meets that one's roof.
fn roof_ends(shape: &BuildingShape, hitbox: [f32; 2], others: &Neighbours) -> [End; 2] {
    let o = shape.overhang.max(0.0);
    let mut ends = [End { reach: o, joined: false, across: (f32::MIN, f32::MAX) }; 2];
    let (w, d) = (hitbox[0], hitbox[1]);
    let along_x = ridge_along_x(shape, w, d);
    let (len, across) = if along_x { (w, d) } else { (d, w) };
    let ridge = shape.height + shape.pitch.max(0.0) * across / 2.0;
    for j in &shape.joins {
        let Some((other, size)) = others(&j.prop).filter(|(o, _)| !o.round) else { continue };
        // Their footprint along our ridge (a0..a1) and across it (b0..b1), ours from 0.
        let (a0, b0, la, lb) = if along_x { (j.at[0], j.at[1], size[0], size[1]) } else { (j.at[1], j.at[0], size[1], size[0]) };
        if !(b0 < across / 2.0 && across / 2.0 < b0 + lb) {
            continue;
        }
        // (The ridge's high end is the east one, or the north one: footprint y grows southward.)
        let end = if (a0 - len).abs() < 1.0 {
            along_x as usize
        } else if (a0 + la).abs() < 1.0 {
            !along_x as usize
        } else {
            continue;
        };
        // Their roof rises away from the wall we touch when their ridge crosses ours.
        let theirs_along = ridge_along_x(&other, size[0], size[1]);
        let k = other.pitch.max(0.0);
        let reach = if theirs_along != along_x && k > 0.01 && other.roof != RoofKind::Flat { (ridge - other.height) / k } else { la / 2.0 };
        // (Across: footprint y grows southward = +z, x eastward = +x: both as the roof's b.)
        ends[end] = End { reach: reach.clamp(o, la), joined: true, across: (b0 - across / 2.0, b0 + lb - across / 2.0) };
    }
    ends
}

/// Whether the ridge runs east to west (along x) on a footprint `w` x `d`.
pub fn ridge_along_x(shape: &BuildingShape, w: f32, d: f32) -> bool {
    match shape.ridge {
        Ridge::Auto => w >= d,
        Ridge::EastWest => true,
        Ridge::NorthSouth => false,
    }
}

/// The cells of a building's atlas ([`Look::pictures`]): wall, roof, gable, base, trim, chimney top.
const CELLS: (usize, usize, usize, usize, usize, usize) = (0, 1, 2, 3, 4, 5);

/// A box building's faces and its height (world pixels); the roof reaching past the
/// walls as `ends` say at the low and high end of its ridge.
fn geometry<'a>(shape: &BuildingShape, hitbox: [f32; 2], look: &Look, atlas: &'a Atlas, ends: [End; 2]) -> (Builder<'a>, f32) {
    let (_, first_opening, first_chimney, first_part) = look.pictures(shape);
    let (c_wall, c_roof, c_gable, c_base, c_trim, _) = CELLS;
    let mut b = Builder::new(atlas, first_opening);
    let kind = roof_of(shape);

    let (w, d) = (hitbox[0].max(8.0) / U, hitbox[1].max(8.0) / U);
    let h = shape.height.max(8.0) / U;
    let (hw, hd) = (w / 2.0, d / 2.0);
    let o = shape.overhang.max(0.0) / U;
    let k = shape.pitch.max(0.0);
    let bh = (shape.base_height / U).clamp(0.0, h);
    let along_x = ridge_along_x(shape, hitbox[0], hitbox[1]);

    let roof_dims = Roof { kind, along_x, w, d, h, k, o };
    // The walls: south, east, north, west, each from its left end as seen from outside.
    let walls: [(WallSide, Vec3, Vec3, f32); 4] = [
        (WallSide::South, vec3(-hw, 0.0, hd), vec3(1.0, 0.0, 0.0), w),
        (WallSide::East, vec3(hw, 0.0, hd), vec3(0.0, 0.0, -1.0), d),
        (WallSide::North, vec3(hw, 0.0, -hd), vec3(-1.0, 0.0, 0.0), w),
        (WallSide::West, vec3(-hw, 0.0, -hd), vec3(0.0, 0.0, 1.0), d),
    ];
    let joined = [ends[0].joined, ends[1].joined];
    // The wall at a joined end of the ridge stands inside the other building.
    let inside = |side: WallSide| match (along_x, side) {
        (true, WallSide::East) | (false, WallSide::North) => joined[1],
        (true, WallSide::West) | (false, WallSide::South) => joined[0],
        _ => false,
    };
    let mut doorways: Vec<doorway::Doorway> = Vec::new();
    for (side, start, dir, len) in walls {
        let end = start + dir * len;
        let hidden = inside(side);
        // Where the middle of opening `op` is along the wall, and those of its own doors it is open at (from the left).
        let middle = |op: &crate::defs::Opening| match side {
            WallSide::South | WallSide::West => op.at / U,
            WallSide::East | WallSide::North => len - op.at / U,
        };
        let sets_in = |op: &crate::defs::Opening| !look.plain && !hidden && op.sill <= 0.0;
        let mut open: Vec<&crate::defs::Opening> = shape.openings.iter().filter(|op| op.side == side && shape.walls && sets_in(op) && !look.hides(shape, hitbox, op)).collect();
        open.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
        let open: Vec<doorway::Doorway> = open.into_iter().map(|op| doorway::Doorway::of(op, start, dir, middle(op) - op.size[0].max(1.0) / U / 2.0)).collect();
        if bh > 0.0 && shape.walls {
            b.wall_round(start, dir, len, (0.0, bh), c_base, hidden, &open);
        }
        doorways.extend(open.iter().cloned());
        let s = start + Vec3::Y * bh;
        if shape.walls {
            let split = look.upper_from.filter(|y| *y > bh && !look.upper.is_empty()).unwrap_or(h);
            b.wall_round(start, dir, len, (bh, split), c_wall, hidden, &open);
            if split < h {
                b.wall_round(start, dir, len, (split, h), first_part + parts::UPPER, hidden, &open);
            }
        }
        // What rises above the eaves at this wall: a gable, or a shed roof's back wall.
        let across_side = if along_x { matches!(side, WallSide::East | WallSide::West) } else { matches!(side, WallSide::North | WallSide::South) };
        let top = |p: Vec3| roof_y(&roof_dims, p.x, p.z);
        match kind {
            RoofKind::Gable if across_side => {
                let mid = (start + end) / 2.0;
                let apex = vec3(mid.x, top(mid), mid.z);
                b.face(&[start + Vec3::Y * h, end + Vec3::Y * h, apex], s, c_gable, hidden);
            }
            RoofKind::Shed => {
                let (ys, ye) = (top(start), top(end));
                if ys > h + 1e-3 || ye > h + 1e-3 {
                    b.face(&[start + Vec3::Y * h, end + Vec3::Y * h, vec3(end.x, ye, end.z), vec3(start.x, ys, start.z)], s, c_gable, hidden);
                }
            }
            _ => {}
        }
        // Its doors and windows.
        let n = dir.cross(Vec3::Y);
        for (i, op) in shape.openings.iter().enumerate().filter(|(i, op)| op.side == side && shape.walls && look.bay != Some(*i) && !look.hides(shape, hitbox, op)) {
            let from_left = middle(op);
            let (ow, oh) = (op.size[0].max(1.0) / U, op.size[1].max(1.0) / U);
            let corner = start + dir * (from_left - ow / 2.0) + Vec3::Y * (op.sill.max(0.0) / U);
            let (across, up) = (dir * ow, Vec3::Y * oh);
            b.rigid.push(Rigid { p: [corner, corner + across, corner + across + up, corner + up], n, cell: first_opening + i, lit: (op.sill > 0.0).then(|| op.picture.clone()), set_in: sets_in(op) });
        }
    }

    // The roof, built with the ridge along `a` and mapped onto x / z.
    let (la, lb) = if along_x { (hw, hd) } else { (hd, hw) };
    let to_xz = |a: f32, y: f32, bb: f32| if along_x { vec3(a, y, bb) } else { vec3(bb, y, -a) };
    // The roof's reach past the walls at the ridge's low (-a) and high (+a) end: the overhang, or
    // on into a joined building. A joined end has no hip and no boards, and what reaches into the
    // other building is no wider than the walls (it would stick out where both are flush).
    let (lo_end, hi_end) = (la + ends[0].reach / U, la + ends[1].reach / U);
    let (m0, m1) = (if joined[0] { la } else { lo_end }, if joined[1] { la } else { hi_end });
    let rb = lb + o;
    // The pieces reaching into joined buildings: their spans along the ridge and across it (to
    // each side of the ridge: no further than the walls or the other building).
    let reaches: Vec<(f32, f32, [f32; 2])> = [(ends[0], -lo_end, -la), (ends[1], la, hi_end)]
        .into_iter()
        .filter(|r| r.0.joined)
        .map(|(e, a0, a1)| (a0, a1, [(lb.min(e.across.1 / U) - 0.02).max(0.0), (lb.min(-e.across.0 / U) - 0.02).max(0.0)]))
        .collect();
    let side_of = |s: f32, span: [f32; 2]| if s > 0.0 { span[0] } else { span[1] };
    let board = |b: &mut Builder, p0: Vec3, p1: Vec3, t: f32| b.tiled(&[p0, p1, p1 - Vec3::Y * t, p0 - Vec3::Y * t], p0 - Vec3::Y * t, c_trim);
    match kind {
        RoofKind::Gable | RoofKind::Hip => {
            let eave = h - k * o;
            let ridge = h + k * lb;
            let hip = |reach: f32, joined: bool| if kind == RoofKind::Hip && !joined { (reach - rb).max(0.0) } else { reach };
            let (rl0, rl1) = (hip(m0, joined[0]), hip(m1, joined[1]));
            for s in [1.0f32, -1.0] {
                let slope = [to_xz(-m0, eave, s * rb), to_xz(m1, eave, s * rb), to_xz(rl1, ridge, 0.0), to_xz(-rl0, ridge, 0.0)];
                let poly: Vec<Vec3> = slope.iter().copied().fold(Vec::new(), |mut v, p| {
                    if v.last().is_none_or(|q: &Vec3| (*q - p).length() > 1e-4) {
                        v.push(p);
                    }
                    v
                });
                b.tiled(&poly, slope[0], c_roof);
                for &(a0, a1, span) in &reaches {
                    let rbx = side_of(s, span);
                    let y = h + k * (lb - rbx);
                    if rbx > 0.0 {
                        b.face(&[to_xz(a0, y, s * rbx), to_xz(a1, y, s * rbx), to_xz(a1, ridge, 0.0), to_xz(a0, ridge, 0.0)], slope[0], c_roof, true);
                    }
                }
                // The board along the eave.
                board(&mut b, to_xz(-m0, eave, s * rb), to_xz(m1, eave, s * rb), BOARD);
                // The ends: a hip, else the boards along the gable's edges.
                for (sign, reach, rl, joined) in [(-1.0f32, m0, rl0, joined[0]), (1.0, m1, rl1, joined[1])] {
                    if joined || s < 0.0 && kind == RoofKind::Hip {
                        continue;
                    }
                    if kind == RoofKind::Hip {
                        let end = [to_xz(sign * reach, eave, -rb), to_xz(sign * reach, eave, rb), to_xz(sign * rl, ridge, 0.0)];
                        b.tiled(&end, end[0], c_roof);
                        board(&mut b, to_xz(sign * reach, eave, -rb), to_xz(sign * reach, eave, rb), BOARD);
                    } else {
                        board(&mut b, to_xz(sign * reach, eave, s * rb), to_xz(sign * reach, ridge, 0.0), BOARD);
                    }
                }
            }
        }
        RoofKind::Shed => {
            let y_at = |bb: f32| h + k * (lb - bb);
            let slope = [to_xz(-m0, y_at(rb), rb), to_xz(m1, y_at(rb), rb), to_xz(m1, y_at(-rb), -rb), to_xz(-m0, y_at(-rb), -rb)];
            b.tiled(&slope, slope[0], c_roof);
            for &(a0, a1, [p, n]) in &reaches {
                b.face(&[to_xz(a0, y_at(p), p), to_xz(a1, y_at(p), p), to_xz(a1, y_at(-n), -n), to_xz(a0, y_at(-n), -n)], slope[0], c_roof, true);
            }
            for (i, (p0, p1)) in [(slope[0], slope[1]), (slope[1], slope[2]), (slope[2], slope[3]), (slope[3], slope[0])].into_iter().enumerate() {
                if !(i == 1 && joined[1] || i == 3 && joined[0]) {
                    board(&mut b, p0, p1, BOARD);
                }
            }
        }
        // (A box building's roof is never round: [`roof_of`].)
        RoofKind::Cone | RoofKind::Dome => {}
        RoofKind::Flat => {
            let y = h + BOARD;
            let top = [to_xz(-m0, y, -rb), to_xz(m1, y, -rb), to_xz(m1, y, rb), to_xz(-m0, y, rb)];
            b.tiled(&top, top[0], c_roof);
            for &(a0, a1, [p, n]) in &reaches {
                b.face(&[to_xz(a0, y, -n), to_xz(a1, y, -n), to_xz(a1, y, p), to_xz(a0, y, p)], top[0], c_roof, true);
            }
            for i in 0..4 {
                if !(i == 1 && joined[1] || i == 3 && joined[0]) {
                    board(&mut b, top[i], top[(i + 1) % 4], BOARD * 2.0);
                }
            }
        }
    }

    if look.chimneys <= 0.0 {
        chimneys(&mut b, shape, &roof_dims, first_chimney);
    }
    if look.plain {
        b.set_rigid(None);
        let height = b.mesh.vertices.iter().map(|v| v.pos.y).fold(h, f32::max) * U;
        for (poly, origin, cell) in std::mem::take(&mut b.late) {
            b.tiled(&poly, origin, cell);
        }
        return (b, height);
    }
    parts::dress(&mut b, look, shape, hitbox, first_part);
    let field = Field::of(look, shape, hitbox).round_doors(doorways);
    natural(&mut b.mesh, &field, look, shape, hitbox);
    b.set_rigid(Some(&field));
    for d in &field.doors {
        b.reveal(d, &field, (c_base, c_wall), bh);
    }
    let height = b.mesh.vertices.iter().map(|v| v.pos.y).fold(h, f32::max) * U;
    let seen = std::mem::take(&mut b.mesh);
    for (poly, origin, cell) in std::mem::take(&mut b.late) {
        b.tiled(&poly, origin, cell);
    }
    natural(&mut b.mesh, &field, look, shape, hitbox);
    b.mesh = seen.with(std::mem::take(&mut b.mesh));
    (b, height)
}

/// How long a piece of a round wall or roof is around it at most (units): short enough that the
/// eye sees a curve.
const ARC_STEP: f32 = 8.0 / U;
/// How far a round building's base stands out of its wall (units): a plinth around its foot.
const PLINTH: f32 = 1.5 / U;

/// The point at angle `a` (radians from the south, turning toward the east) on the ellipse of
/// radii `rx` (east) and `rz` (south) round the model's middle, on the ground, and the way out of
/// it there.
fn on_ring(rx: f32, rz: f32, a: f32) -> (Vec3, Vec3) {
    let (s, c) = a.sin_cos();
    (vec3(rx * s, 0.0, rz * c), vec3(s / rx.max(1e-4), 0.0, c / rz.max(1e-4)).normalize_or_zero())
}

/// How many pieces go around an ellipse of radii `rx`, `rz` ([`ARC_STEP`] long each at most).
fn ring_pieces(rx: f32, rz: f32) -> usize {
    // (Its length by Ramanujan's approximation.)
    let length = std::f32::consts::PI * (3.0 * (rx + rz) - ((3.0 * rx + rz) * (rx + 3.0 * rz)).sqrt());
    ((length / ARC_STEP).ceil() as usize).clamp(24, 256)
}

/// The angles round a ring of `n` even pieces (0 to a full turn), cut too where doorways `gaps`
/// begin and end.
fn ring_angles(n: usize, gaps: &[Gap]) -> Vec<f32> {
    let tau = std::f32::consts::TAU;
    let mut angles: Vec<f32> = (0..=n).map(|i| tau * i as f32 / n as f32).collect();
    for g in gaps {
        for e in [g.0 - g.1, g.0 + g.1] {
            let e = e.rem_euclid(tau);
            if angles.iter().all(|a| (a - e).abs() > 1e-5) {
                angles.push(e);
            }
        }
    }
    angles.sort_by(f32::total_cmp);
    angles
}

impl Builder<'_> {
    /// A band of curved wall all round the ellipse of radii `rx`, `rz` from height `y0` to `y1`
    /// (units), cell `cell` tiled along it from the south (its width stretched a little, so whole
    /// copies go round without a seam) and up from `y0`; over doorways `gaps` (angles on this
    /// ellipse) it begins at the doorway's top.
    fn ring_band(&mut self, cell: usize, rx: f32, rz: f32, y0: f32, y1: f32, gaps: &[Gap]) {
        let angles = ring_angles(ring_pieces(rx, rz), gaps);
        let n = angles.len() - 1;
        let ring: Vec<(Vec3, Vec3)> = angles.iter().map(|&a| on_ring(rx, rz, a)).collect();
        let mut arcs = vec![0.0f32];
        for i in 0..n {
            arcs.push(arcs[i] + (ring[i + 1].0 - ring[i].0).length());
        }
        let size = self.atlas.cells[cell].1;
        let cw = arcs[n] / (arcs[n] / size.x).round().max(1.0);
        let ch = size.y.max(1e-3);
        for i in 0..n {
            // (Over a doorway the band begins at its top.)
            let low = gaps.iter().filter(|g| in_gap((angles[i] + angles[i + 1]) / 2.0, g, 0.0)).map(|g| g.2).fold(y0, f32::max);
            if low >= y1 - 1e-5 {
                continue;
            }
            // Heights: the band's ends and the picture's rows between them.
            let mut ys = vec![low];
            let mut j = ((low - y0) / ch + 1e-4).floor() + 1.0;
            while y0 + j * ch < y1 - 1e-4 {
                ys.push(y0 + j * ch);
                j += 1.0;
            }
            ys.push(y1);
            let (s0, s1) = (arcs[i], arcs[i + 1]);
            // Cut where one copy of the picture ends and the next begins.
            let mut cuts = vec![s0];
            let mut k = (s0 / cw).floor() + 1.0;
            while k * cw < s1 - 1e-4 {
                cuts.push(k * cw);
                k += 1.0;
            }
            cuts.push(s1);
            let at = |s: f32| {
                let t = ((s - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0);
                (ring[i].0.lerp(ring[i + 1].0, t), ring[i].1.lerp(ring[i + 1].1, t).normalize_or_zero())
            };
            for c in cuts.windows(2) {
                let (sa, sb) = (c[0], c[1]);
                let copy = ((sa + 1e-4) / cw).floor();
                let (ua, ub) = (sa / cw - copy, sb / cw - copy);
                let ((pa, na), (pb, nb)) = (at(sa), at(sb));
                for y in ys.windows(2) {
                    let (ya, yb) = (y[0], y[1]);
                    let row = ((ya - y0) / ch + 1e-4).floor();
                    let (va, vb) = ((ya - y0) / ch - row, (yb - y0) / ch - row);
                    let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
                    self.mesh.push_each(&[
                        (pa + Vec3::Y * ya, uv(ua, va), na),
                        (pb + Vec3::Y * ya, uv(ub, va), nb),
                        (pb + Vec3::Y * yb, uv(ub, vb), nb),
                        (pa + Vec3::Y * yb, uv(ua, vb), na),
                    ]);
                }
            }
        }
    }

    /// A flat ring at height `y` between the ellipses of radii `inner` and `outer` (x, z), all of
    /// it cell `cell`'s middle colour, facing up or (`up` false) down; left open over doorways
    /// `gaps` that reach above it.
    fn ring_cap(&mut self, cell: usize, inner: Vec2, outer: Vec2, y: f32, up: bool, gaps: &[Gap]) {
        let angles = ring_angles(ring_pieces(outer.x, outer.y), gaps);
        let uv = self.atlas.uv(cell, Vec2::splat(0.5));
        let normal = if up { Vec3::Y } else { -Vec3::Y };
        for w in angles.windows(2) {
            let (a0, a1) = (w[0], w[1]);
            if gaps.iter().any(|g| g.2 > y && in_gap((a0 + a1) / 2.0, g, 0.0)) {
                continue;
            }
            let (p0, p1) = (on_ring(inner.x, inner.y, a0).0 + Vec3::Y * y, on_ring(inner.x, inner.y, a1).0 + Vec3::Y * y);
            let (q0, q1) = (on_ring(outer.x, outer.y, a0).0 + Vec3::Y * y, on_ring(outer.x, outer.y, a1).0 + Vec3::Y * y);
            self.mesh.push(&[(p0, uv), (q0, uv), (q1, uv), (p1, uv)], normal);
        }
    }

    /// A door set into a round wall ([`crate::defs::Opening::depth`]): the opening `size` wide
    /// and high (units) at angle `a` of the wall on the ellipse of radii `wall`, `depth` deep; its
    /// sides lined with cell `side_cell` (`base` high with `base_cell` from the plinth of radii
    /// `plinth`), its top's underside, and picture `cell` flat and straight across its back.
    #[allow(clippy::too_many_arguments)]
    fn recess(&mut self, cell: usize, side_cell: usize, base_cell: usize, wall: Vec2, plinth: Vec2, base: f32, a: f32, size: Vec2, depth: f32) {
        let (p, n) = on_ring(wall.x, wall.y, a);
        let t = vec3(wall.x * a.cos(), 0.0, -wall.y * a.sin()).normalize_or_zero();
        // (The way out at the middle, flattened: the back is upright and square to it.)
        let out = vec3(n.x, 0.0, n.z).normalize_or_zero();
        let back = p - out * depth;
        let (b0, b1) = (back - t * (size.x / 2.0), back + t * (size.x / 2.0));
        let edge = |r: Vec2, side: f32| on_ring(r.x, r.y, a + side * size.x / 2.0 / ring_speed(r.x, r.y, a)).0;
        // The sides: from the wall's face (the plinth's below its top) back to the door.
        for (side, b, normal) in [(-1.0, b0, t), (1.0, b1, -t)] {
            let width = |e: Vec3| (e - b).length();
            let (lo, hi) = (base.min(size.y), size.y);
            if lo > 0.0 {
                let e = edge(plinth, side);
                if side < 0.0 { self.upright(base_cell, b, e, 0.0, lo, normal, width(e)) } else { self.upright(base_cell, e, b, 0.0, lo, normal, width(e)) }
            }
            let e = edge(wall, side);
            if side < 0.0 { self.upright(side_cell, b, e, lo, hi, normal, width(e)) } else { self.upright(side_cell, e, b, lo, hi, normal, width(e)) }
        }
        // The underside of its top, from the curve of the wall back to the door.
        let pieces = ((size.x / (ARC_STEP / 2.0)).ceil() as usize).clamp(2, 16);
        let uv = self.atlas.uv(side_cell, Vec2::splat(0.5));
        let y = Vec3::Y * size.y;
        for i in 0..pieces {
            let (f0, f1) = (i as f32 / pieces as f32, (i + 1) as f32 / pieces as f32);
            let curve = |f: f32| on_ring(wall.x, wall.y, a + (f * 2.0 - 1.0) * size.x / 2.0 / ring_speed(wall.x, wall.y, a)).0;
            self.mesh.push(&[(b0.lerp(b1, f0) + y, uv), (curve(f0) + y, uv), (curve(f1) + y, uv), (b0.lerp(b1, f1) + y, uv)], -Vec3::Y);
        }
        // The door across the back.
        let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
        self.mesh.push(&[(b0, uv(0.0, 0.0)), (b1, uv(1.0, 0.0)), (b1 + y, uv(1.0, 1.0)), (b0 + y, uv(0.0, 1.0))], out);
    }

    /// Picture `cell` bent along the round wall of radii `rx`, `rz`: its middle at angle `a`
    /// (radians), `size` wide and high (units) from height `y0`, a little out from the wall
    /// (`side` 1), or in from it facing the middle (-1: a round room's inside, seen from there).
    #[allow(clippy::too_many_arguments)]
    fn bent(&mut self, cell: usize, rx: f32, rz: f32, a: f32, y0: f32, size: Vec2, side: f32) {
        let (s, c) = a.sin_cos();
        // (How fast the ellipse's point moves with the angle there: the half width as an angle.)
        let speed = (rx * c).hypot(rz * s).max(1e-4);
        let half = size.x / 2.0 / speed;
        let n = ((size.x / (ARC_STEP / 2.0)).ceil() as usize).clamp(2, 16);
        let edge = |i: usize| {
            let (p, nn) = on_ring(rx, rz, a - half + 2.0 * half * i as f32 / n as f32);
            let u = i as f32 / n as f32;
            (p + nn * (PROUD * side), nn * side.signum(), if side < 0.0 { 1.0 - u } else { u })
        };
        for i in 0..n {
            let ((p0, n0, u0), (p1, n1, u1)) = (edge(i), edge(i + 1));
            let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
            let (b0, b1) = (Vec3::Y * y0, Vec3::Y * (y0 + size.y));
            self.mesh.push_each(&[(p0 + b0, uv(u0, 0.0), n0), (p1 + b0, uv(u1, 0.0), n1), (p1 + b1, uv(u1, 1.0), n1), (p0 + b1, uv(u0, 1.0), n0)]);
        }
    }

    /// A roof turned round the middle (a cone or a dome) over the ellipse of radii `eaves` (x, z),
    /// its shape `profile`: from the eaves inward, each point how far out it is (1 = the eaves, 0
    /// = the middle) and how high. The roof's picture keeps its size: in rows up the slope, the
    /// slices of the ring showing it part by part (whole copies go round at the eaves), each its
    /// part's middle as wide as the slice is there.
    fn turned_roof(&mut self, cell: usize, eaves: Vec2, profile: &[(f32, f32)]) {
        let n = ring_pieces(eaves.x, eaves.y);
        let size = self.atlas.cells[cell].1;
        let ring: Vec<(Vec3, Vec3)> = (0..=n).map(|i| on_ring(eaves.x, eaves.y, std::f32::consts::TAU * i as f32 / n as f32)).collect();
        // The profile on the mean radius: out (units from the middle) and up, with the length up
        // the slope so far; cut where a row of the picture ends. (One for every slice: the rows
        // run round an oval roof as rings.)
        let reach = (eaves.x + eaves.y) / 2.0;
        let mut stations: Vec<(f32, f32, f32)> = vec![(profile[0].0, profile[0].1, 0.0)];
        for w in profile.windows(2) {
            let ((fa, ya), (fb, yb)) = (w[0], w[1]);
            let (s0, len) = (stations.last().map_or(0.0, |s| s.2), ((fa - fb) * reach).hypot(yb - ya));
            let mut k = (s0 / size.y).floor() + 1.0;
            while k * size.y < s0 + len - 1e-4 {
                let t = (k * size.y - s0) / len.max(1e-6);
                stations.push((fa + (fb - fa) * t, ya + (yb - ya) * t, k * size.y));
                k += 1.0;
            }
            stations.push((fb, yb, s0 + len));
        }
        for i in 0..n {
            let ((e0, n0), (e1, n1)) = (ring[i], ring[i + 1]);
            // A station's normal: across the slope at it, outward and up (the average of the
            // slope below and above it, so the roof shades smooth), on this slice's radius.
            let here = (e0.length() + e1.length()) / 2.0;
            let slope_normal = |a: (f32, f32, f32), b: (f32, f32, f32)| vec2(b.1 - a.1, (a.0 - b.0) * here).normalize_or_zero();
            let normals: Vec<Vec2> = (0..stations.len())
                .map(|j| {
                    let below = (j > 0).then(|| slope_normal(stations[j - 1], stations[j]));
                    let above = (j + 1 < stations.len()).then(|| slope_normal(stations[j], stations[j + 1]));
                    match (below, above) {
                        (Some(a), Some(b)) => (a + b).normalize_or_zero(),
                        (Some(a), None) | (None, Some(a)) => a,
                        (None, None) => vec2(0.0, 1.0),
                    }
                })
                .collect();
            let chord = (e1 - e0).length();
            let parts = (size.x / chord.max(1e-3)).round().max(1.0);
            let mid = ((i as f32) % parts + 0.5) / parts;
            for j in 0..stations.len() - 1 {
                let ((fa, ya, sa), (fb, yb, sb)) = (stations[j], stations[j + 1]);
                let row = ((sa + 1e-4) / size.y).floor();
                let (va, vb) = (sa / size.y - row, sb / size.y - row);
                let (wa, wb) = (fa / parts / 2.0, fb / parts / 2.0);
                let (ma, mb) = (normals[j], normals[j + 1]);
                let nn = |h: Vec3, m: Vec2| (h * m.x + Vec3::Y * m.y).normalize_or_zero();
                let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
                let at = |e: Vec3, f: f32, y: f32| vec3(e.x * f, y, e.z * f);
                let quad = [
                    (at(e0, fa, ya), uv(mid - wa, va), nn(n0, ma)),
                    (at(e1, fa, ya), uv(mid + wa, va), nn(n1, ma)),
                    (at(e1, fb, yb), uv(mid + wb, vb), nn(n1, mb)),
                    (at(e0, fb, yb), uv(mid - wb, vb), nn(n0, mb)),
                ];
                // (At the point the quad's top edge is one point: a triangle.)
                if fb <= 1e-5 {
                    self.mesh.push_each(&[quad[0], quad[1], (quad[2].0, uv(mid, vb), quad[2].2)]);
                } else {
                    self.mesh.push_each(&quad);
                }
            }
        }
    }
}

/// A round building's faces and its height (world pixels): walls round the ellipse
/// inside the hitbox, a base standing out of them as a plinth, doors and windows bent along them
/// at their angles, and a cone, a dome or a flat roof ([`roof_of`]) with its edge and chimneys.
fn round_geometry<'a>(shape: &BuildingShape, hitbox: [f32; 2], look: &Look, atlas: &'a Atlas) -> (Builder<'a>, f32) {
    let (_, first_opening, first_chimney, first_part) = look.pictures(shape);
    let (c_wall, c_roof, _, c_base, c_trim, c_top) = CELLS;
    let mut b = Builder::new(atlas, first_opening);
    let kind = roof_of(shape);
    let (w, d) = (hitbox[0].max(8.0) / U, hitbox[1].max(8.0) / U);
    let (rx, rz) = (w / 2.0, d / 2.0);
    let h = shape.height.max(8.0) / U;
    let o = shape.overhang.max(0.0) / U;
    let k = shape.pitch.max(0.0);
    let bh = (shape.base_height / U).clamp(0.0, h);
    let roof_dims = Roof { kind, along_x: true, w, d, h, k, o };

    if shape.walls {
        // (Doors set into the wall open it: the gaps on each ellipse they cut.)
        let set_in = |o: &&crate::defs::Opening| o.sill <= 0.0 && o.depth > 0.0;
        let gaps = |r: Vec2| -> Vec<Gap> {
            shape.openings.iter().filter(set_in).map(|o| {
                let a = o.angle.to_radians();
                (a, o.size[0].max(1.0) / U / 2.0 / ring_speed(r.x, r.y, a), o.size[1].max(1.0) / U)
            }).collect()
        };
        let (wall, plinth) = (vec2(rx, rz), vec2(rx + PLINTH, rz + PLINTH));
        if bh > 0.0 {
            b.ring_band(c_base, plinth.x, plinth.y, 0.0, bh, &gaps(plinth));
            b.ring_cap(c_top, wall, plinth, bh, true, &gaps(wall));
        }
        b.ring_band(c_wall, rx, rz, bh, h, &gaps(wall));
        for (i, op) in shape.openings.iter().enumerate() {
            let size = vec2(op.size[0].max(1.0), op.size[1].max(1.0)) / U;
            if set_in(&op) {
                let depth = (op.depth / U).min(rx.min(rz) / 2.0);
                b.recess(first_opening + i, c_wall, if bh > 0.0 { c_base } else { c_wall }, wall, if bh > 0.0 { plinth } else { wall }, bh, op.angle.to_radians(), vec2(size.x, size.y.min(h)), depth);
                continue;
            }
            // (Over the plinth where it reaches down to it.)
            let (ox, oz) = if op.sill.max(0.0) / U < bh { (rx + PLINTH, rz + PLINTH) } else { (rx, rz) };
            b.bent(first_opening + i, ox, oz, op.angle.to_radians(), op.sill.max(0.0) / U, size, if look.plain { 1.0 } else { PROUD_ROUND / PROUD });
            if op.sill > 0.0 {
                // (Its pane, flat, touches the curve's middle.)
                let a = op.angle.to_radians();
                let (p, n) = on_ring(ox, oz, a);
                let along = Vec3::Y.cross(n).normalize_or_zero() * size.x;
                let foot = p + n * if look.plain { PROUD } else { PROUD_ROUND } + Vec3::Y * (op.sill / U) - along / 2.0;
                b.panes.push(Pane { corners: [foot, foot + along, foot + Vec3::Y * size.y], out: n, picture: op.picture.clone() });
            }
        }
    }

    // The roof, its edge and the eaves' underside.
    let (ex, ez) = (rx + o, rz + o);
    let rise = k * rx.min(rz);
    match kind {
        RoofKind::Flat => {
            let y = h + BOARD;
            let n = ring_pieces(ex, ez);
            let top: Vec<Vec3> = (0..n).map(|i| on_ring(ex, ez, std::f32::consts::TAU * i as f32 / n as f32).0 + Vec3::Y * y).collect();
            b.tiled(&top, top[0], c_roof);
            b.ring_band(c_trim, ex, ez, h - BOARD, y, &[]);
            b.ring_cap(c_top, vec2(rx, rz), vec2(ex, ez), h - BOARD, false, &[]);
        }
        RoofKind::Dome => {
            let profile: Vec<(f32, f32)> = (0..=12).map(|i| (i as f32 / 12.0 * std::f32::consts::FRAC_PI_2).sin_cos()).map(|(s, c)| (c, h + rise * s)).collect();
            b.turned_roof(c_roof, vec2(ex, ez), &profile);
            b.ring_band(c_trim, ex, ez, h - BOARD, h, &[]);
            b.ring_cap(c_top, vec2(rx, rz), vec2(ex, ez), h - BOARD, false, &[]);
        }
        _ => {
            let eave = h - k * o;
            b.turned_roof(c_roof, vec2(ex, ez), &[(1.0, eave), (0.0, h + rise)]);
            b.ring_band(c_trim, ex, ez, eave - BOARD, eave, &[]);
            b.ring_cap(c_top, vec2(rx, rz), vec2(ex, ez), eave - BOARD, false, &[]);
        }
    }
    chimneys(&mut b, shape, &roof_dims, first_chimney);
    if !look.plain {
        parts::dress_round(&mut b, look, shape, hitbox, first_part);
        let field = Field::of(look, shape, hitbox);
        natural(&mut b.mesh, &field, look, shape, hitbox);
        for p in &mut b.panes {
            p.corners = p.corners.map(|c| field.at(c));
        }
    }
    let height = b.mesh.vertices.iter().map(|v| v.pos.y).fold(h, f32::max) * U;
    (b, height)
}

/// How far a round room's kerb stands in from its wall on every side (units): the kerb hides in
/// the whole wall where both are drawn (a picture of the whole model), and the two never meet face
/// to face where one sector is cut down beside a whole one.
const KERB_IN: f32 = 0.5 / U;

/// The wall thickness and height a round room is made with (world pixels): beside the wall
/// blocks of a house's rooms (a tile thick, 48 high), a ring half a tile thick leaves room inside.
pub const ROOM_WALL: f32 = 16.0;
pub const ROOM_HEIGHT: f32 = 48.0;

/// Where a round room's sectors begin (radians from the south toward the east), the last one's
/// end ([`std::f32::consts::TAU`]) after them: about a tile of its wall each, at least eight. Its
/// model holds each sector whole and as a kerb ([`Model::parts`]: sector `k` whole is part
/// `2k`, its kerb `2k + 1`), each drawn and cut down apart ([`Placed::sectors`]).
pub fn room_sectors(hitbox: [f32; 2]) -> Vec<f32> {
    let (rx, rz) = (hitbox[0].max(8.0) / 2.0, hitbox[1].max(8.0) / 2.0);
    let length = std::f32::consts::PI * (3.0 * (rx + rz) - ((3.0 * rx + rz) * (rx + 3.0 * rz)).sqrt());
    let n = ((length / U).round() as usize).clamp(8, 256);
    (0..=n).map(|k| std::f32::consts::TAU * k as f32 / n as f32).collect()
}

/// How fast the point of the ellipse of radii `rx`, `rz` moves with the angle at `a` ([`on_ring`]).
fn ring_speed(rx: f32, rz: f32, a: f32) -> f32 {
    (rx * a.cos()).hypot(rz * a.sin()).max(1e-4)
}

/// How far along the ellipse of radii `rx`, `rz` angle `a` is from the south (units).
fn arc_at(rx: f32, rz: f32, a: f32) -> f32 {
    let n = ((a.abs() / std::f32::consts::TAU * 128.0).ceil() as usize).max(1);
    let step = a / n as f32;
    (0..n).map(|i| ring_speed(rx, rz, (i as f32 + 0.5) * step) * step).sum()
}

/// A round room's doorway: its middle (an angle), half its width there (an angle) and its height
/// (units).
type Gap = (f32, f32, f32);

/// Whether angle `a` is in doorway `g`, `grow` (an angle) wider on each side.
fn in_gap(a: f32, g: &Gap, grow: f32) -> bool {
    let d = (a - g.0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    d.abs() < g.1 + grow
}

/// A round room's wall as [`room_geometry`] builds it: the ellipse of the outer face (radii,
/// units), the thickness, the doorways, how wide one copy of the wall's picture is round the
/// outer and the inner face.
struct RoomWall<'g> {
    outer: Vec2,
    thick: f32,
    gaps: &'g [Gap],
    copies: (f32, f32),
}

impl Builder<'_> {
    /// Picture `cell` upright on the flat face from ground points `p0` to `p1` (units), from
    /// height `y0` to `y1`, facing `n`: `width` of the picture across it, its rows from the ground.
    #[allow(clippy::too_many_arguments)]
    fn upright(&mut self, cell: usize, p0: Vec3, p1: Vec3, y0: f32, y1: f32, n: Vec3, width: f32) {
        let size = self.atlas.cells[cell].1;
        let ch = size.y.max(1e-3);
        let u1 = (width / size.x.max(1e-3)).min(1.0);
        let mut y = y0;
        while y < y1 - 1e-5 {
            let row = ((y + 1e-5) / ch).floor();
            let top = ((row + 1.0) * ch).min(y1);
            let (va, vb) = (y / ch - row, top / ch - row);
            let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
            self.mesh.push(&[(p0 + Vec3::Y * y, uv(0.0, va)), (p1 + Vec3::Y * y, uv(u1, va)), (p1 + Vec3::Y * top, uv(u1, vb)), (p0 + Vec3::Y * top, uv(0.0, vb))], n);
            y = top;
        }
    }

    /// One face of a round room's wall round the ellipse of radii `r` from angle `a0` to `a1`
    /// (a short piece), from height `y0` to `y1`: its picture's copies `copy` long counted from
    /// the south, its rows from the ground; facing out of the ring (`side` 1) or into the room
    /// (-1).
    #[allow(clippy::too_many_arguments)]
    fn arc_face(&mut self, cell: usize, r: Vec2, a0: f32, a1: f32, y0: f32, y1: f32, side: f32, copy: f32) {
        let size = self.atlas.cells[cell].1;
        let ch = size.y.max(1e-3);
        let (s0, s1) = (arc_at(r.x, r.y, a0), arc_at(r.x, r.y, a1));
        let mut cuts = vec![s0];
        let mut k = (s0 / copy).floor() + 1.0;
        while k * copy < s1 - 1e-5 {
            cuts.push(k * copy);
            k += 1.0;
        }
        cuts.push(s1);
        let at = |s: f32| {
            let a = a0 + (a1 - a0) * ((s - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0);
            let (p, n) = on_ring(r.x, r.y, a);
            (p, n * side)
        };
        for c in cuts.windows(2) {
            let (sa, sb) = (c[0], c[1]);
            let piece = ((sa + 1e-5) / copy).floor();
            let (ua, ub) = (sa / copy - piece, sb / copy - piece);
            // (Seen from inside the picture runs the other way: mirrored, it reads as outside.)
            let (ua, ub) = if side < 0.0 { (1.0 - ua, 1.0 - ub) } else { (ua, ub) };
            let ((pa, na), (pb, nb)) = (at(sa), at(sb));
            let mut y = y0;
            while y < y1 - 1e-5 {
                let row = ((y + 1e-5) / ch).floor();
                let top = ((row + 1.0) * ch).min(y1);
                let (va, vb) = (y / ch - row, top / ch - row);
                let uv = |u: f32, v: f32| self.atlas.uv(cell, vec2(u, v));
                self.mesh.push_each(&[(pa + Vec3::Y * y, uv(ua, va), na), (pb + Vec3::Y * y, uv(ub, va), nb), (pb + Vec3::Y * top, uv(ub, vb), nb), (pa + Vec3::Y * top, uv(ua, vb), na)]);
                y = top;
            }
        }
    }

    /// A sector of round room wall `w` from angle `a0` to `a1`, `top` high, `inset` in from it on
    /// every side (a kerb): its outer and inner faces, its top, the undersides over doorways, the
    /// doorways' sides and its own two ends, all of cell `cell`.
    fn room_sector(&mut self, cell: usize, w: &RoomWall, a0: f32, a1: f32, top: f32, inset: f32) {
        let (outer, inner) = (w.outer - inset, w.outer - w.thick + inset);
        let mid = (outer + inner) / 2.0;
        let turn = |a: f32| inset / ring_speed(mid.x, mid.y, a);
        let (a0, a1) = (a0 + turn(a0), a1 - turn(a1));
        if a1 <= a0 {
            return;
        }
        // Pieces short enough to look round, cut where a doorway begins or ends.
        let mut stations = vec![a0, a1];
        for g in w.gaps {
            for e in [g.0 - g.1 - turn(g.0), g.0 + g.1 + turn(g.0)] {
                for e in [e - std::f32::consts::TAU, e, e + std::f32::consts::TAU] {
                    if a0 < e && e < a1 {
                        stations.push(e);
                    }
                }
            }
        }
        stations.sort_by(f32::total_cmp);
        let mut cuts = vec![a0];
        for s in stations.windows(2) {
            let n = ((arc_at(w.outer.x, w.outer.y, s[1]) - arc_at(w.outer.x, w.outer.y, s[0])) / ARC_STEP).ceil().max(1.0) as usize;
            cuts.extend((1..=n).map(|i| s[0] + (s[1] - s[0]) * i as f32 / n as f32));
        }
        // How high each piece's wall begins: over a doorway, at the doorway's top.
        let low = |a: f32| w.gaps.iter().filter(|g| in_gap(a, g, turn(g.0))).map(|g| g.2).fold(0.0f32, f32::max);
        let lows: Vec<f32> = cuts.windows(2).map(|c| low((c[0] + c[1]) / 2.0)).collect();
        let tangent = |a: f32| vec3(mid.x * a.cos(), 0.0, -mid.y * a.sin()).normalize_or_zero();
        let at = |r: Vec2, a: f32| on_ring(r.x, r.y, a).0;
        // (The top: the picture's top band across it, a wall picture's coping, as on wall blocks.)
        let top_uv = |f: f32| self.atlas.uv(cell, vec2(0.5, 1.0 - 0.125 * (1.0 - f)));
        for (i, c) in cuts.windows(2).enumerate() {
            let (p, q, y0) = (c[0], c[1], lows[i]);
            if y0 >= top {
                continue;
            }
            self.arc_face(cell, outer, p, q, y0, top, 1.0, w.copies.0);
            self.arc_face(cell, inner, p, q, y0, top, -1.0, w.copies.1);
            let y = Vec3::Y * top;
            self.mesh.push(&[(at(inner, p) + y, top_uv(0.0)), (at(outer, p) + y, top_uv(1.0)), (at(outer, q) + y, top_uv(1.0)), (at(inner, q) + y, top_uv(0.0))], Vec3::Y);
            if y0 > 0.0 {
                let y = Vec3::Y * y0;
                let uv = self.atlas.uv(cell, Vec2::splat(0.5));
                self.mesh.push(&[(at(inner, p) + y, uv), (at(outer, p) + y, uv), (at(outer, q) + y, uv), (at(inner, q) + y, uv)], -Vec3::Y);
            }
        }
        // A doorway's sides: where the wall's foot steps up to the doorway's top or down again.
        for i in 1..lows.len() {
            let (a, (l, r)) = (cuts[i], (lows[i - 1].min(top), lows[i].min(top)));
            if (l - r).abs() > 1e-5 {
                let n = if l < r { tangent(a) } else { -tangent(a) };
                self.upright(cell, at(inner, a), at(outer, a), l.min(r), l.max(r), n, w.thick);
            }
        }
        // Its ends (seen where the sector beside it is cut down).
        if lows[0] < top {
            self.upright(cell, at(outer, a0), at(inner, a0), lows[0], top, -tangent(a0), w.thick);
        }
        if lows[lows.len() - 1] < top {
            self.upright(cell, at(inner, a1), at(outer, a1), lows[lows.len() - 1], top, tangent(a1), w.thick);
        }
    }
}

/// A round room's faces, its height (world pixels) and its parts: a ring of wall
/// [`BuildingShape::room_wall`] thick inside the hitbox, no roof, its doors gaps to walk through
/// with the wall going on above them, its windows on the inside; built in sectors
/// ([`room_sectors`]), each whole and as a kerb [`crate::grid::STUB`] high.
fn room_geometry(shape: &BuildingShape, hitbox: [f32; 2], atlas: &Atlas) -> (Mesh, f32, Vec<std::ops::Range<u32>>) {
    let first_opening = CELLS.5 + 1;
    let c_wall = CELLS.0;
    let mut b = Builder::new(atlas, first_opening);
    let outer = vec2(hitbox[0].max(8.0), hitbox[1].max(8.0)) / U / 2.0;
    let thick = (shape.room_wall / U).clamp(1.0 / U, outer.min_element() - 1.0 / U);
    let h = shape.height.max(8.0) / U;
    let stub = (crate::grid::STUB / U).min(h);
    let mid = outer - thick / 2.0;
    let gaps: Vec<Gap> = shape.openings.iter().filter(|o| o.sill <= 0.0).map(|o| {
        let a = o.angle.to_radians();
        (a, o.size[0].max(1.0) / U / 2.0 / ring_speed(mid.x, mid.y, a), o.size[1].max(1.0) / U)
    }).collect();
    // (Whole copies of the picture round each face, as round a tower.)
    let size = atlas.cells[c_wall].1;
    let copy = |r: Vec2| {
        let length = arc_at(r.x, r.y, std::f32::consts::TAU);
        length / (length / size.x.max(1e-3)).round().max(1.0)
    };
    let wall = RoomWall { outer, thick, gaps: &gaps, copies: (copy(outer), copy(outer - thick)) };
    let bounds = room_sectors(hitbox);
    let mut parts = Vec::new();
    for s in bounds.windows(2) {
        let start = b.mesh.indices.len() as u32;
        b.room_sector(c_wall, &wall, s[0], s[1], h, 0.0);
        // The windows on the inside, with the sector their middle is in.
        for (i, op) in shape.openings.iter().enumerate().filter(|(_, o)| o.sill > 0.0) {
            let a = op.angle.to_radians().rem_euclid(std::f32::consts::TAU);
            if s[0] <= a && a < s[1] {
                let size = vec2(op.size[0].max(1.0), op.size[1].max(1.0)) / U;
                b.bent(first_opening + i, outer.x - thick, outer.y - thick, a, op.sill / U, size, -1.0);
            }
        }
        parts.push(start..b.mesh.indices.len() as u32);
        let start = b.mesh.indices.len() as u32;
        b.room_sector(c_wall, &wall, s[0], s[1], stub, KERB_IN);
        parts.push(start..b.mesh.indices.len() as u32);
    }
    (b.mesh, h * U, parts)
}

/// The chimneys of `shape` on roof `roof`: each from inside the roof to its `rise` above the
/// roof's highest point under it.
fn chimneys(b: &mut Builder, shape: &BuildingShape, roof: &Roof, first_chimney: usize) {
    let (hw, hd, h) = (roof.w / 2.0, roof.d / 2.0, roof.h);
    for (i, c) in shape.chimneys.iter().enumerate() {
        let (cx, cz) = (c.at[0] / U - hw, c.at[1] / U - hd);
        let (sx, sz) = (c.size[0].max(2.0) / U / 2.0, c.size[1].max(2.0) / U / 2.0);
        let corners = [vec3(cx - sx, 0.0, cz + sz), vec3(cx + sx, 0.0, cz + sz), vec3(cx + sx, 0.0, cz - sz), vec3(cx - sx, 0.0, cz - sz)];
        let high = corners.iter().map(|p| roof_y(roof, p.x, p.z)).fold(h, f32::max);
        let (y0, y1) = (h - 0.05, high + c.rise.max(0.0) / U);
        for j in 0..4 {
            let (p, q) = (corners[j], corners[(j + 1) % 4]);
            let s = p + Vec3::Y * y0;
            b.tiled(&[s, q + Vec3::Y * y0, q + Vec3::Y * y1, p + Vec3::Y * y1], s, first_chimney + i);
        }
        let top: Vec<Vec3> = corners.iter().map(|p| *p + Vec3::Y * y1).collect();
        b.tiled(&top, top[0], CELLS.5);
    }
}

/// A building standing on the map as the game draws it: its shape, its footprint unturned (the
/// prop's hitbox), where it stands (the middle of its footprint's south edge as placed: the feet
/// of props) and how it is turned. What the pointer finds on it ([`Placed::sight`]).
pub struct Placed<'a> {
    pub shape: &'a BuildingShape,
    pub hitbox: [f32; 2],
    pub feet: Vec2,
    pub facing: crate::entity::Facing,
}

/// A door of a building the view shows ([`Placed::doors`]): the middle of its foot on the wall
/// (world pixels), the way out through it (a step south or east), its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenDoor {
    pub at: Vec2,
    pub out: Vec2,
    pub width: f32,
    pub height: f32,
    /// How far it is set into the wall (world pixels; [`crate::defs::Opening::depth`]).
    pub depth: f32,
}

/// Where a line of sight meets a building ([`Placed::sight`]): how high (world pixels) and the
/// door drawn there, if it is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightHit {
    pub z: f32,
    pub door: Option<SeenDoor>,
}

/// A window of a building on the map ([`Placed::windows`]): the middle of its foot on the wall's
/// foot line (world pixels), the way out through it (a step south, east, north or west), the
/// wall's way from the window's left edge to its right as seen from outside, its width, how high
/// its bottom is and its height, and its picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenWindow<'a> {
    pub foot: Vec2,
    pub out: Vec2,
    pub along: Vec2,
    pub width: f32,
    pub sill: f32,
    pub height: f32,
    pub picture: &'a TextureRef,
}

/// Whether the view shows a wall whose way out is `out` (map: x east, y south): the view looks
/// from the south-east, so a wall facing south or east, or any way nearer the south-east than
/// the south-west and the north-east.
pub(crate) fn faces_view(out: Vec2) -> bool {
    out.dot(vec2(1.0, 1.0)) > 0.01
}

/// The warm light a lit window casts on the ground outside ([`SeenWindow::light`]): a pool as
/// wide as a small lamp's, weaker, so a house doesn't light its street.
pub const WINDOW_LIGHT: crate::defs::LightSpec = crate::defs::LightSpec { radius: 2.0, color: [255, 196, 120], intensity: 1.0, flicker: false, offset: None };

/// How far out from the wall's foot the light of a window lies at least (world pixels): added to
/// it the height of the window's middle ([`SeenWindow::light_out`]), as light through a higher
/// window falls further out. Far enough that the pool lies on the ground and only its edge
/// reaches the wall the window is in.
pub const WINDOW_LIGHT_OUT: f32 = 14.0;

impl SeenWindow<'_> {
    /// Whether the view shows its face (it is on a wall facing south or east; on a round
    /// building toward the viewer's side of it).
    pub fn faces_view(&self) -> bool {
        faces_view(self.out)
    }

    /// Point `across` (0 = its left edge, 1 = its right one, seen from outside) `up` (0 = its
    /// bottom, 1 = its top) of the window where the view shows it: the ground point the camera
    /// shows there ([`LIFT`]).
    pub fn seen_at(&self, across: f32, up: f32) -> Vec2 {
        let z = self.sill + up * self.height;
        self.foot + self.along * ((across - 0.5) * self.width) - vec2(z, z) * LIFT
    }

    /// Its pane's corners where the view shows them ([`Self::seen_at`]): bottom left, bottom
    /// right, top right, top left as seen from outside.
    pub fn pane(&self) -> [Vec2; 4] {
        [self.seen_at(0.0, 0.0), self.seen_at(1.0, 0.0), self.seen_at(1.0, 1.0), self.seen_at(0.0, 1.0)]
    }

    /// How far out from the wall's foot its light lies on the ground: [`WINDOW_LIGHT_OUT`] and
    /// the height of its middle, at most two tiles.
    pub fn light_out(&self) -> f32 {
        (WINDOW_LIGHT_OUT + self.sill + self.height / 2.0).min(64.0)
    }

    /// The light it casts at `strength` (0..1, [`crate::render::lighting::window_light`]): on
    /// the ground in front of the wall, out from under it ([`Self::light_out`]).
    pub fn light(&self, strength: f32) -> crate::light::Light {
        let spec = crate::defs::LightSpec { intensity: WINDOW_LIGHT.intensity * strength.clamp(0.0, 1.0), ..WINDOW_LIGHT };
        crate::light::Light::new(self.foot + self.out * self.light_out(), &spec)
    }

    /// The window of a building drawn mirrored (a picture flipped left to right) about `feet`:
    /// the screen's mirror is the map's x and y swapped around the feet (its picture mirrored
    /// with it: `along` then runs from its right edge to its left).
    pub fn mirrored(self, feet: Vec2) -> Self {
        let swap = |v: Vec2| vec2(v.y, v.x);
        SeenWindow { foot: feet + swap(self.foot - feet), out: swap(self.out), along: swap(self.along), ..self }
    }
}

/// The windows of building prop `p` standing at `feet` turned `facing` (mirrored when `flip`),
/// lit from inside: for each on a wall the view shows, its light on the ground at full strength
/// ([`SeenWindow::light`]) and its pane where the view shows it ([`SeenWindow::pane`]) with its
/// picture; a far wall's window gives neither (its pool would lie behind the house, where the
/// view shows the house's own roof, and light that). None when it isn't a building or its windows stay
/// dark.
pub fn glows(p: &crate::defs::PropDef, facing: crate::entity::Facing, feet: Vec2, flip: bool) -> impl Iterator<Item = Glow> + '_ {
    let middle = feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0);
    p.building.iter().flat_map(move |shape| {
        Placed { shape, hitbox: p.hitbox, feet, facing }.windows().map(|w| if flip { w.mirrored(middle) } else { w }).map(|w| (w.faces_view().then(|| w.light(1.0)), w.faces_view().then(|| (w.pane(), w.picture.clone())))).collect::<Vec<_>>()
    })
}

/// A lit window ([`glows`]): its light at full strength (none where the view can't see the
/// ground it falls on: [`map_glows`]) and, when the view shows the window, its pane's corners
/// and picture.
pub type Glow = (Option<crate::light::Light>, Option<([Vec2; 4], TextureRef)>);

/// The buildings standing on `map` as scenery (those `keep` keeps), each with whether it is placed mirrored.
pub fn map_buildings<'a>(map: &crate::map::Map, db: &'a Database, keep: impl Fn(&crate::decor::Decor) -> bool) -> Vec<(Placed<'a>, bool)> {
    map.decor
        .iter()
        .filter(|d| keep(d))
        .filter_map(|d| {
            let p = db.prop(map.decor_defs.get(d.def as usize)?)?;
            Some((Placed { shape: p.building.as_ref()?, hitbox: p.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: d.facing() }, d.flip))
        })
        .collect()
}

/// Which of the buildings standing on `footprints` (world pixels) a way in at `zone` (a portal's
/// or a transition's rectangle) leads into: the nearest one whose footprint, grown by half a tile
/// `ts`, the zone touches (a house's door zone lies in its front wall's row or the tile before it).
pub fn door_owner(footprints: &[gfx::math::Rect], zone: gfx::math::Rect, ts: f32) -> Option<usize> {
    let middle = zone.center();
    let away = |r: &gfx::math::Rect| vec2((r.x - middle.x).max(middle.x - (r.x + r.w)).max(0.0), (r.y - middle.y).max(middle.y - (r.y + r.h)).max(0.0)).length();
    let m = ts / 2.0;
    footprints
        .iter()
        .enumerate()
        .filter(|(_, r)| gfx::math::Rect::new(r.x - m, r.y - m, r.w + 2.0 * m, r.h + 2.0 * m).overlaps(&zone))
        .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))
        .map(|(i, _)| i)
}

/// Whether a building's windows stay dark at night, from what is known of the insides its doors
/// lead into (each: a light burned there when the hero last left, no light, or never seen): dark
/// when one was left with every light out and none with a light; seen nowhere, it glows by the hour.
pub fn windows_dark(inside: impl IntoIterator<Item = Option<bool>>) -> bool {
    let (mut dark, mut lit) = (false, false);
    for seen in inside.into_iter().flatten() {
        (dark, lit) = (dark || !seen, lit || seen);
    }
    dark && !lit
}

/// The lit windows of the buildings standing on `map` as scenery ([`glows`]), a window's light
/// left out where the ground it falls on is hidden behind a building as the view shows it (behind
/// its own roof, for the windows of the far walls, or behind the house in front): it would light
/// that roof instead. Only the scenery `keep` keeps; the windows of decoration number `dark` says
/// stay dark (the building still stands, hiding the light behind it).
pub fn map_glows(map: &crate::map::Map, db: &Database, keep: impl Fn(&crate::decor::Decor) -> bool, dark: impl Fn(usize) -> bool) -> Vec<Glow> {
    let mut out: Vec<Glow> = map
        .decor
        .iter()
        .enumerate()
        .filter(|&(i, d)| keep(d) && !dark(i))
        .map(|(_, d)| d)
        .filter_map(|d| Some((d, db.prop(map.decor_defs.get(d.def as usize)?)?)))
        .filter(|(_, p)| p.building.is_some())
        .flat_map(|(d, p)| glows(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip))
        .collect();
    let buildings = map_buildings(map, db, &keep);
    for (light, _) in &mut out {
        if light.as_ref().is_some_and(|l| buildings.iter().any(|(b, flip)| b.hides_at(l.pos, *flip))) {
            *light = None;
        }
    }
    out
}

/// A picture as a window in it looks lit from inside at night (drawn over lit windows): clear
/// glass (bluish or pale pixels) glowing warm with its shades kept as the glow's, coloured glass
/// (strong colours: a stained-glass window) glowing in its own colours, everything else (frame,
/// bars, sill, the stones around) dimmed, as seen against the light.
pub fn lit_picture(image: &Image) -> Image {
    let mut out = image.clone();
    let ramp = |x: f32, from: f32, width: f32| ((x - from) / width).clamp(0.0, 1.0);
    for px in out.bytes.as_chunks_mut::<4>().0 {
        let [r, g, b] = [px[0], px[1], px[2]].map(|c| c as f32 / 255.0);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        // Coloured glass: strongly coloured and not dark (a brown frame is neither).
        let stained = ramp((hi - lo) / hi.max(1e-3), 0.45, 0.15) * ramp(hi, 0.35, 0.15);
        // Clear glass: blue over red, or nearly white (a reflection).
        let clear = ramp(b - r, 0.04, 0.16).max(ramp(lo, 0.66, 0.2)) * (1.0 - stained);
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        let warm = [1.0, 0.62 + 0.35 * lum, 0.30 + 0.30 * lum];
        // (Coloured glass at full brightness, a little warmed by the lamp behind it.)
        let own = [r, g, b].map(|c| c / hi.max(1e-3));
        let dim = [r, g, b].map(|c| c * 0.4);
        for (k, c) in px[..3].iter_mut().enumerate() {
            let tinted = own[k] * 0.75 + warm[k] * 0.25;
            let v = dim[k] * (1.0 - clear - stained) + warm[k].min(1.0) * clear + tinted.min(1.0) * stained;
            *c = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    out
}

/// A screen lift of one world pixel up: a point `z` world pixels up is seen where ground point
/// `p - (z, z) * LIFT` is (the figure renderer's camera from 30° above, over the isometric
/// ground; the editor's Build tool picks walls with the same).
pub const LIFT: f32 = crate::grid::HEIGHT * crate::grid::UPRIGHT;

impl Placed<'_> {
    /// The footprint as placed (width and depth swapped when it is turned a quarter).
    fn size(&self) -> Vec2 {
        use crate::entity::Facing;
        match self.facing {
            Facing::Left | Facing::Right => vec2(self.hitbox[1], self.hitbox[0]),
            _ => vec2(self.hitbox[0], self.hitbox[1]),
        }
    }

    /// The middle of the footprint as placed.
    fn middle(&self) -> Vec2 {
        self.feet - vec2(0.0, self.size().y / 2.0)
    }

    /// A point of the building's own frame (x east, z south from its middle, unturned) on the
    /// map, turned as the model is ([`crate::render::model`]: a quarter turn about the vertical).
    pub(crate) fn to_map(&self, local: Vec2) -> Vec2 {
        use crate::entity::Facing;
        let (x, z) = (local.x, local.y);
        self.middle()
            + match self.facing {
                Facing::Down => vec2(x, z),
                Facing::Left => vec2(-z, x),
                Facing::Right => vec2(z, -x),
                Facing::Up => vec2(-x, -z),
            }
    }

    /// [`Self::to_map`] the other way.
    fn to_local(&self, p: Vec2) -> Vec2 {
        use crate::entity::Facing;
        let d = p - self.middle();
        match self.facing {
            Facing::Down => d,
            Facing::Left => vec2(d.y, -d.x),
            Facing::Right => vec2(-d.y, d.x),
            Facing::Up => -d,
        }
    }

    /// Where opening `o` is on the map: the middle of its foot on the wall's foot line and the way
    /// out through it (a step south, east, north or west; on a round building out of the curve
    /// there, a unit step any way).
    fn opening_at(&self, o: &crate::defs::Opening) -> (Vec2, Vec2) {
        let (hw, hd) = (self.hitbox[0] / 2.0, self.hitbox[1] / 2.0);
        // (Its middle along the wall and the way out, in the building's own frame: by its angle
        // round a round one; on a box one `at` from the west end of the south and north walls,
        // from the north end of the east and west ones.)
        let (mid, out) = if self.shape.round {
            let (p, n) = on_ring(hw, hd, o.angle.to_radians());
            (vec2(p.x, p.z), vec2(n.x, n.z))
        } else {
            match o.side {
                WallSide::South => (vec2(o.at - hw, hd), vec2(0.0, 1.0)),
                WallSide::North => (vec2(o.at - hw, -hd), vec2(0.0, -1.0)),
                WallSide::East => (vec2(hw, o.at - hd), vec2(1.0, 0.0)),
                WallSide::West => (vec2(-hw, o.at - hd), vec2(-1.0, 0.0)),
            }
        };
        let at = self.to_map(mid);
        let out = self.to_map(mid + out) - at;
        (at, if self.shape.round { out.normalize_or_zero() } else { out.round() })
    }

    /// A point of the building's own frame on the map ([`Self::to_map`]), mirrored about its
    /// middle when `flip` (as the model of a decoration placed mirrored).
    pub(crate) fn to_map_flipped(&self, local: Vec2, flip: bool) -> Vec2 {
        let (p, m) = (self.to_map(local), self.middle());
        if flip {
            m + vec2(p.y - m.y, p.x - m.x)
        } else {
            p
        }
    }

    /// The footprint on the map (mirrored when `flip`: the model drawn mirrored has its width and
    /// depth swapped about its middle).
    pub fn footprint(&self, flip: bool) -> gfx::math::Rect {
        let size = self.size();
        let size = if flip { vec2(size.y, size.x) } else { size };
        gfx::math::Rect::new(self.middle().x - size.x / 2.0, self.middle().y - size.y / 2.0, size.x, size.y)
    }

    /// Where map point `p` lies round a round building (placed mirrored when `flip`): its angle
    /// as [`crate::defs::Opening::angle`] counts it (degrees from the south toward the east, 0
    /// to 360, in the building's own frame: turned and mirrored back).
    pub fn angle_of(&self, p: Vec2, flip: bool) -> f32 {
        let m = self.middle();
        let p = if flip { m + vec2(p.y - m.y, p.x - m.x) } else { p };
        let l = self.to_local(p);
        (l.x / (self.hitbox[0] / 2.0).max(1.0)).atan2(l.y / (self.hitbox[1] / 2.0).max(1.0)).to_degrees().rem_euclid(360.0)
    }

    /// A round room's wall on the map ([`BuildingShape::room_wall`]; mirrored when `flip`): the
    /// ring inside its footprint and its doorways. None for anything else.
    pub fn ring(&self, flip: bool) -> Option<crate::grid::Ring> {
        let s = self.shape;
        if !s.is_room() {
            return None;
        }
        let size = self.size();
        let size = if flip { vec2(size.y, size.x) } else { size };
        let outer = gfx::math::Rect::new(self.middle().x - size.x / 2.0, self.middle().y - size.y / 2.0, size.x, size.y);
        let (hw, hd) = (self.hitbox[0] / 2.0, self.hitbox[1] / 2.0);
        let doors = s
            .openings
            .iter()
            .filter(|o| o.sill <= 0.0)
            .map(|o| {
                let (p, _) = on_ring(hw, hd, o.angle.to_radians());
                let at = self.to_map_flipped(vec2(p.x, p.z), flip);
                (at, (at - self.middle()).normalize_or_zero(), o.size[0].max(1.0))
            })
            .collect();
        Some(crate::grid::Ring { outer, thick: s.room_wall.min(size.min_element() / 2.0 - 1.0).max(1.0), doors })
    }

    /// A round room's windows on the map (its openings with a sill; mirrored when `flip`): the
    /// middle of each one's foot on the wall's inner face, the way into the room there (a unit
    /// step), its width, its sill's and its top's height (world pixels). Empty for anything else.
    pub fn room_windows(&self, flip: bool) -> Vec<(Vec2, Vec2, f32, f32, f32)> {
        let s = self.shape;
        if !s.is_room() {
            return Vec::new();
        }
        let (hw, hd) = (self.hitbox[0] / 2.0, self.hitbox[1] / 2.0);
        let t = s.room_wall.clamp(1.0, (hw.min(hd) - 1.0).max(1.0));
        s.openings
            .iter()
            .filter(|o| o.sill > 0.0)
            .map(|o| {
                let (p, _) = on_ring(hw - t, hd - t, o.angle.to_radians());
                let at = self.to_map_flipped(vec2(p.x, p.z), flip);
                let inward = (self.middle() - at).normalize_or_zero();
                (at, inward, o.size[0].max(1.0), o.sill, o.sill + o.size[1].max(1.0))
            })
            .collect()
    }

    /// A round room's sectors on the map ([`room_sectors`]; mirrored when `flip`): the ground
    /// each covers (a rectangle round its piece of wall), in the order of the model's parts.
    pub fn sectors(&self, flip: bool) -> Vec<gfx::math::Rect> {
        let (hw, hd) = (self.hitbox[0] / 2.0, self.hitbox[1] / 2.0);
        let t = self.shape.room_wall.clamp(1.0, (hw.min(hd) - 1.0).max(1.0));
        room_sectors(self.hitbox)
            .windows(2)
            .map(|s| {
                let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for i in 0..=4 {
                    let a = s[0] + (s[1] - s[0]) * i as f32 / 4.0;
                    for (rx, rz) in [(hw, hd), (hw - t, hd - t)] {
                        let (p, _) = on_ring(rx, rz, a);
                        let g = self.to_map_flipped(vec2(p.x, p.z), flip);
                        (lo, hi) = (lo.min(g), hi.max(g));
                    }
                }
                gfx::math::Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
            })
            .collect()
    }

    /// The doors (openings without a sill) on the walls the view shows: those facing south and
    /// east as the building stands turned (round: facing anywhere between south-west and
    /// north-east through the south-east).
    pub fn doors(&self) -> Vec<SeenDoor> {
        if !self.shape.walls || self.shape.is_room() {
            return Vec::new();
        }
        self.shape
            .openings
            .iter()
            .filter(|o| o.sill <= 0.0)
            .filter_map(|o| {
                let (at, out) = self.opening_at(o);
                faces_view(out).then_some(SeenDoor { at, out, width: o.size[0].max(1.0), height: o.size[1].max(1.0), depth: if self.shape.round { o.depth.max(0.0) } else { 0.0 } })
            })
            .collect()
    }

    /// Its windows (openings with a sill), wherever they are: on the walls the view shows and on
    /// the far ones. None for a roof alone, nor for a building whose windows stay dark
    /// ([`BuildingShape::lit_windows`]).
    pub fn windows(&self) -> impl Iterator<Item = SeenWindow<'_>> + '_ {
        let lit = self.shape.walls && self.shape.lit_windows && !self.shape.is_room();
        self.shape.openings.iter().filter(move |o| lit && o.sill > 0.0).map(move |o| {
            let (foot, out) = self.opening_at(o);
            // (Seen from outside, the wall runs from left to right a quarter turn from the way
            // out; on a round building along the curve's tangent at the window's middle.)
            SeenWindow { foot, out, along: vec2(out.y, -out.x), width: o.size[0].max(1.0), sill: o.sill, height: o.size[1].max(1.0), picture: &o.picture }
        })
    }

    /// What of the building stands over map point `p`: from how high to how high (world
    /// pixels). Its walls rise from the ground to the roof over its footprint (a roof alone
    /// from the walls' height); past the walls the roof's eaves reach out as far as its overhang.
    /// Chimneys and the roof running on into a joined building are left out.
    fn span_at(&self, p: Vec2) -> Option<(f32, f32)> {
        let s = self.shape;
        let q = self.to_local(p);
        let (w, d) = (self.hitbox[0], self.hitbox[1]);
        let o = s.overhang.max(0.0);
        if s.round {
            // (Round: inside the ellipse of the walls, or of the eaves.)
            let within = |grow: f32| (q.x / (w / 2.0 + grow).max(1e-3)).hypot(q.y / (d / 2.0 + grow).max(1e-3)) <= 1.0;
            if !within(o) {
                return None;
            }
            let r = Roof { kind: roof_of(s), along_x: true, w: w / U, d: d / U, h: s.height.max(8.0) / U, k: s.pitch.max(0.0), o: o / U };
            let top = roof_y(&r, q.x / U, q.y / U) * U;
            return Some(match (within(0.0), s.walls) {
                (true, true) => (0.0, top),
                (true, false) => (s.height.max(8.0), top),
                (false, _) => (top - BOARD * U * 2.0, top),
            });
        }
        if q.x.abs() > w / 2.0 + o || q.y.abs() > d / 2.0 + o {
            return None;
        }
        let r = Roof { kind: roof_of(s), along_x: ridge_along_x(s, w, d), w: w / U, d: d / U, h: s.height.max(8.0) / U, k: s.pitch.max(0.0), o: s.overhang.max(0.0) / U };
        let top = roof_y(&r, q.x / U, q.y / U) * U;
        let inside = q.x.abs() <= w / 2.0 && q.y.abs() <= d / 2.0;
        match (inside, s.walls) {
            (true, true) => Some((0.0, top)),
            (true, false) => Some((s.height.max(8.0), top)),
            // (The eaves: a board's thickness under the roof.)
            (false, _) => Some((top - BOARD * U * 2.0, top)),
        }
    }

    /// Map point `p` swapped about the building's middle: the map as a building placed mirrored
    /// sees it (its x and y swapped, as its model is drawn). It is its own inverse.
    fn mirror_point(&self, p: Vec2) -> Vec2 {
        let m = self.middle();
        m + vec2(p.y - m.y, p.x - m.x)
    }

    /// [`Self::hides`] for a building placed mirrored when `flip`: the mirrored building seen from
    /// `g` is the plain one seen from `g` mirrored (the line of sight runs along the diagonal,
    /// which the mirror keeps).
    pub fn hides_at(&self, g: Vec2, flip: bool) -> bool {
        self.hides(if flip { self.mirror_point(g) } else { g })
    }

    /// [`Self::sight`] for a building placed mirrored when `flip`, its door mirrored back onto the map.
    pub fn sight_at(&self, g: Vec2, flip: bool) -> Option<SightHit> {
        if !flip {
            return self.sight(g);
        }
        let mut hit = self.sight(self.mirror_point(g))?;
        if let Some(door) = &mut hit.door {
            (door.at, door.out) = (self.mirror_point(door.at), vec2(door.out.y, door.out.x));
        }
        Some(hit)
    }

    /// Whether the building stands in front of ground point `g` as the view shows it: what is
    /// drawn there is the building, not the ground.
    pub fn hides(&self, g: Vec2) -> bool {
        let s = self.shape;
        // (A round room is low and open: what lies inside it shows.)
        if s.is_room() {
            return false;
        }
        let size = self.size();
        let reach = (s.height.max(8.0) + s.pitch.max(0.0) * size.x.max(size.y) / 2.0 + 2.0) * LIFT;
        let (lo, hi) = (self.middle() - size / 2.0 - s.overhang.max(0.0), self.middle() + size / 2.0 + s.overhang.max(0.0));
        // (The line of sight runs from `g` up towards the viewer, south and east.)
        if g.x + reach < lo.x || g.y + reach < lo.y || g.x > hi.x || g.y > hi.y {
            return false;
        }
        self.sight(g).is_some()
    }

    /// Where the line of sight through ground point `g` (what the pointer shows on the ground)
    /// first meets the building as drawn, and the door it meets there: its walls and roof, seen
    /// from above at the game's angle.
    pub fn sight(&self, g: Vec2) -> Option<SightHit> {
        let s = self.shape;
        // (A round room has no door to pick: its doorways are gaps, and who stands inside is
        // found, not its wall.)
        if s.is_room() {
            return None;
        }
        let size = self.size();
        let highest = s.height.max(8.0) + s.pitch.max(0.0) * size.x.max(size.y) / 2.0 + 2.0;
        // From the top down (the viewer's side first), a world pixel at a time.
        let mut z = highest;
        while z >= 0.0 {
            let p = g + vec2(z, z) * LIFT;
            if let Some((lo, hi)) = self.span_at(p) {
                if (lo..=hi).contains(&z) {
                    // A door: the point is on its wall, within its width and under its top.
                    // (On a round wall the door's edges lie behind the line along its middle by
                    // as much as the curve falls away over half its width.)
                    // (A door set into the wall stands that much further in.)
                    let bend = |dr: &SeenDoor| if s.round { (dr.width / 2.0).powi(2) / self.hitbox[0].min(self.hitbox[1]).max(1.0) + dr.depth } else { 0.0 };
                    let door = self.doors().into_iter().find(|dr| {
                        let along = vec2(-dr.out.y, dr.out.x);
                        let off = p - dr.at;
                        off.dot(dr.out).abs() <= LIFT * 1.5 + bend(dr) && off.dot(along).abs() <= dr.width / 2.0 && z <= dr.height
                    });
                    return Some(SightHit { z, door });
                }
            }
            z -= 1.0;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{Opening, StylePart};

    fn plain(_: &TextureRef) -> Option<Picture> {
        None
    }

    /// The pictures of a straight building: its atlas, and where its openings' and its chimneys' cells begin.
    fn atlas_for(shape: &BuildingShape, picture: &dyn Fn(&TextureRef) -> Option<Picture>) -> (Atlas, usize, usize) {
        let (pics, openings, chimneys, _) = Look::of(shape, [160.0, 128.0], None, 0).pictures(shape);
        (Atlas::pack(&pics, picture), openings, chimneys)
    }

    fn shape(roof: RoofKind) -> BuildingShape {
        BuildingShape { roof, uneven: Some(0.0), wall: TextureRef::new("w", 0), roof_picture: TextureRef::new("r", 0), ..Default::default() }
    }

    fn bounds(m: &Model) -> (Vec3, Vec3) {
        m.vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(v.pos), hi.max(v.pos)))
    }

    #[test]
    fn a_gable_house_stands_on_its_footprint_under_its_roof() {
        let b = build(&shape(RoofKind::Gable), [224.0, 160.0], &plain);
        let (lo, hi) = bounds(&b.model);
        // Walls on the footprint, the roof reaching 6 px past them.
        assert!((lo.x + 7.0 / 2.0 + 6.0 / 32.0).abs() < 1e-3 && (hi.z - (5.0 / 2.0 + 6.0 / 32.0)).abs() < 1e-3, "{lo} {hi}");
        assert!(lo.y.abs() < 1e-4);
        // The ridge: 64 px of wall and 3/4 of half the depth (80 px) above it.
        assert!((b.height - (64.0 + 0.75 * 80.0)).abs() < 0.01, "{}", b.height);
        assert!(b.model.vertices.len() < u16::MAX as usize, "{}", b.model.vertices.len());
        // Every corner's picture coordinates lie in the atlas.
        assert!(b.model.vertices.iter().all(|v| (0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y)));
    }

    #[test]
    fn the_ridge_follows_the_longer_side_unless_told() {
        let deep = build(&shape(RoofKind::Gable), [96.0, 192.0], &plain);
        assert!((deep.height - (64.0 + 0.75 * 48.0)).abs() < 0.01, "{}", deep.height);
        let across = build(&BuildingShape { ridge: Ridge::EastWest, ..shape(RoofKind::Gable) }, [96.0, 192.0], &plain);
        assert!((across.height - (64.0 + 0.75 * 96.0)).abs() < 0.01, "{}", across.height);
    }

    #[test]
    fn every_roof_kind_and_its_parts_build() {
        for roof in [RoofKind::Gable, RoofKind::Hip, RoofKind::Shed, RoofKind::Flat, RoofKind::Cone, RoofKind::Dome] {
            let mut s = shape(roof);
            s.base = TextureRef::new("b", 0);
            s.base_height = 12.0;
            s.openings = vec![Opening { side: WallSide::South, at: 50.0, picture: TextureRef::new("door", 0), size: [24.0, 36.0], sill: 0.0, ..Default::default() }, Opening { side: WallSide::East, at: 40.0, picture: TextureRef::new("win", 0), size: [20.0, 20.0], sill: 24.0, ..Default::default() }];
            s.chimneys = vec![crate::defs::Chimney { at: [40.0, 60.0], picture: TextureRef::default(), size: [12.0, 12.0], rise: 14.0 }];
            let b = build(&s, [160.0, 128.0], &plain);
            assert!(!b.model.indices.is_empty() && b.model.indices.iter().all(|&i| (i as usize) < b.model.vertices.len()), "{roof:?}");
            // The chimney rises over the roof.
            let roof_top = match roof {
                // (A box building with a round roof gets a hip roof.)
                RoofKind::Gable | RoofKind::Hip | RoofKind::Cone | RoofKind::Dome => 64.0 + 0.75 * 64.0,
                RoofKind::Shed => 64.0 + 0.75 * 128.0,
                RoofKind::Flat => 64.0,
            };
            assert!(b.height > roof_top - 1.0, "{roof:?} {}", b.height);
        }
    }

    #[test]
    fn a_roof_alone_has_no_walls() {
        let b = build(&BuildingShape { walls: false, height: 48.0, ..shape(RoofKind::Gable) }, [160.0, 128.0], &plain);
        let (lo, _) = bounds(&b.model);
        // Nothing below the eaves (the roof's edge hangs a little lower than the walls' top).
        assert!(lo.y > 48.0 / 32.0 - 0.3, "{lo}");
        assert!((b.height - (48.0 + 0.75 * 64.0)).abs() < 0.01, "{}", b.height);
    }

    #[test]
    fn joined_buildings_hide_each_other_and_share_a_roof() {
        use crate::defs::Join;
        // A 224 x 160 hall (ridge east-west) and a 128 x 160 wing south of its east end (ridge
        // north-south, into the hall).
        let hall = BuildingShape { joins: vec![Join { prop: "wing".into(), at: [96.0, 160.0] }], ..shape(RoofKind::Gable) };
        let wing = BuildingShape { joins: vec![Join { prop: "hall".into(), at: [-96.0, -160.0] }], ridge: Ridge::NorthSouth, ..shape(RoofKind::Gable) };
        let (h2, w2) = (hall.clone(), wing.clone());
        let others = move |id: &str| match id {
            "hall" => Some((h2.clone(), [224.0, 160.0])),
            "wing" => Some((w2.clone(), [128.0, 160.0])),
            _ => None,
        };
        let w = build_joined(&wing, [128.0, 160.0], None, 0, &plain, &others);
        // The wing's roof runs north past its wall into the hall (as far as its ridge needs to meet
        // the hall's roof: 64 px), no wider than its walls there.
        let (lo, _) = bounds(&w.model);
        assert!((lo.z - (-2.5 - 64.0 / 32.0)).abs() < 0.05, "{lo}");
        // The hall's ridge runs along the wing's wall: it doesn't reach into the wing.
        let h = build_joined(&hall, [224.0, 160.0], None, 0, &plain, &others);
        let (_, hi) = bounds(&h.model);
        assert!((hi.z - (2.5 + 6.0 / 32.0)).abs() < 1e-3, "{hi}");
    }

    #[test]
    fn a_door_sits_on_its_wall_where_it_says() {
        let mut s = shape(RoofKind::Gable);
        s.openings = vec![Opening { side: WallSide::South, at: 32.0, picture: TextureRef::new("door", 0), size: [24.0, 36.0], sill: 0.0, ..Default::default() }];
        let b = build(&s, [160.0, 128.0], &plain);
        // The door's quad: x from 20 to 44 px from the west end, just in front of the south wall.
        let door: Vec<&SkinVertex> = b.model.vertices.iter().filter(|v| (v.pos.z - (2.0 + PROUD)).abs() < 1e-4).collect();
        assert_eq!(door.len(), 4);
        let xs: Vec<f32> = door.iter().map(|v| v.pos.x * 32.0 + 80.0).collect();
        assert!(xs.iter().all(|x| (*x - 20.0).abs() < 0.01 || (*x - 44.0).abs() < 0.01), "{xs:?}");
        assert!(door.iter().all(|v| (v.pos.z - (2.0 + PROUD)).abs() < 1e-4 && v.normal.z > 0.99));
    }

    /// A house 160 x 128 with a window on each wall (each at another place along it) and a door.
    fn windowed() -> BuildingShape {
        let win = |side, at| Opening { side, at, picture: TextureRef::new("win", 1), size: [20.0, 24.0], sill: 22.0, ..Default::default() };
        let mut s = shape(RoofKind::Gable);
        s.openings = vec![win(WallSide::South, 40.0), win(WallSide::East, 30.0), win(WallSide::North, 100.0), win(WallSide::West, 90.0), Opening { side: WallSide::South, at: 110.0, picture: TextureRef::new("door", 0), size: [24.0, 50.0], sill: 0.0, ..Default::default() }];
        s
    }

    #[test]
    fn a_window_lights_where_its_opening_is_drawn_on_every_side_and_turn() {
        use crate::entity::Facing;
        let s = windowed();
        let hitbox = [160.0, 128.0];
        let model = build(&s, hitbox, &plain).model;
        // Each window's quad in the model (units: x east, y up, z south), by the wall it faces.
        let quad = |n: Vec3| -> Vec<Vec3> {
            let half = if n.x.abs() > 0.5 { hitbox[0] / 2.0 } else { hitbox[1] / 2.0 } / U;
            model.vertices.iter().filter(|v| v.normal.dot(n) > 0.99 && (v.pos.dot(n) - (half + PROUD)).abs() < 1e-4 && (0.6..1.45).contains(&v.pos.y)).map(|v| v.pos).collect()
        };
        let normals = [vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0), vec3(-1.0, 0.0, 0.0)];
        for facing in [Facing::Down, Facing::Left, Facing::Right, Facing::Up] {
            let placed = Placed { shape: &s, hitbox, feet: vec2(400.0, 300.0), facing };
            let windows: Vec<SeenWindow> = placed.windows().collect();
            // The door is no window.
            assert_eq!(windows.len(), 4, "{facing:?}");
            let mut shown = 0;
            for (w, n) in windows.iter().zip(normals) {
                // The opening's corners as the model has them, on the map as the building stands
                // and where the view shows them (less the little it stands out of the wall).
                let mut drawn: Vec<Vec2> = quad(n).iter().map(|p| placed.to_map(vec2(p.x, p.z) * U) - Vec2::splat(p.y * U) * LIFT - w.out * PROUD * U).collect();
                assert_eq!(drawn.len(), 4, "{facing:?} {n}");
                for c in w.pane() {
                    let k = drawn.iter().position(|d| (*d - c).length() < 0.01).unwrap_or_else(|| panic!("{facing:?} {n}: pane corner {c} isn't one of {drawn:?}"));
                    drawn.remove(k);
                }
                // Its foot on the wall's foot line, the way out away from the middle, its light
                // on the ground outside in front of it.
                let middle = placed.middle();
                assert!((w.foot - middle).dot(w.out) > 60.0 && w.out.length() == 1.0, "{facing:?} {n}: {w:?}");
                let light = w.light(1.0);
                assert!(((light.pos - w.foot).dot(w.out) - w.light_out()).abs() < 1e-3 && w.light_out() > WINDOW_LIGHT_OUT + w.sill);
                let q = placed.to_local(light.pos);
                assert!(q.x.abs() > hitbox[0] / 2.0 || q.y.abs() > hitbox[1] / 2.0, "{facing:?} {n}: the light lies outside the walls");
                shown += w.faces_view() as usize;
            }
            // Two walls of four face the view whichever way it is turned.
            assert_eq!(shown, 2, "{facing:?}");
        }
        // Turned a quarter (Right: its south wall faces east), the south window lights its own wall:
        // its foot east of the middle, the way out east.
        let placed = Placed { shape: &s, hitbox, feet: vec2(400.0, 300.0), facing: Facing::Right };
        let south = placed.windows().next().unwrap();
        assert_eq!(south.out, vec2(1.0, 0.0));
        assert!((south.foot.x - (placed.middle().x + 64.0)).abs() < 1e-3, "{south:?}");
    }

    #[test]
    fn a_window_lights_only_ground_the_view_shows() {
        use crate::decor::{Decor, DecorLayer};
        let mut db = Database::default();
        db.props.push(crate::defs::PropDef { building: Some(windowed()), hitbox: [160.0, 128.0], ..crate::defs::PropDef::fresh("house") });
        db.reindex();
        let mut map = crate::map::Map::new("m", 40, 40);
        let house = Decor { def: map.decor_slot("house"), x: 400, y: 600, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        map.decor.push(house);
        // South, east, north, west: the far walls' windows would light the house's own roof.
        let seen = |map: &crate::map::Map| map_glows(map, &db, |_| true, |_| false).iter().map(|(l, p)| (l.is_some(), p.is_some())).collect::<Vec<_>>();
        assert_eq!(seen(&map), vec![(true, true), (true, true), (false, false), (false, false)]);
        // A second house just south of it hides the ground under its south window (its roof
        // would light up); the pane itself is still drawn, the house in front covers it as drawn.
        map.decor.push(Decor { y: 600 + 168, ..house });
        assert_eq!(seen(&map)[..2], [(false, true), (true, true)]);
        // Scenery left out (hidden in the editor's Outliner) neither glows nor hides.
        let first = map_glows(&map, &db, |d| d.y == 600, |_| false);
        assert_eq!(first.iter().map(|(l, _)| l.is_some()).collect::<Vec<_>>(), vec![true, true, false, false]);
    }

    #[test]
    fn dark_windows_and_roofs_alone_light_nothing() {
        let s = windowed();
        let count = |s: &BuildingShape| Placed { shape: s, hitbox: [160.0, 128.0], feet: vec2(0.0, 0.0), facing: crate::entity::Facing::Down }.windows().count();
        assert_eq!(count(&s), 4);
        assert_eq!(count(&BuildingShape { lit_windows: false, ..s.clone() }), 0);
        assert_eq!(count(&BuildingShape { walls: false, ..s.clone() }), 0);
        // The field: on unless a definition says otherwise, written only when off.
        assert!(BuildingShape::default().lit_windows);
        let old: BuildingShape = ron::from_str("(height: 64.0)").unwrap();
        assert!(old.lit_windows);
        assert!(!ron::to_string(&old).unwrap().contains("lit_windows"));
        let dark = BuildingShape { lit_windows: false, ..old };
        let text = ron::to_string(&dark).unwrap();
        assert!(text.contains("lit_windows:false"), "{text}");
        assert_eq!(ron::from_str::<BuildingShape>(&text).unwrap(), dark);
    }

    #[test]
    fn a_mirrored_building_has_its_windows_mirrored() {
        let s = windowed();
        let placed = Placed { shape: &s, hitbox: [160.0, 128.0], feet: vec2(400.0, 300.0), facing: crate::entity::Facing::Down };
        let middle = placed.middle();
        let plain = placed.windows().next().unwrap();
        let w = plain.mirrored(middle);
        // The south window of a mirrored house is seen on its east wall.
        assert_eq!(w.out, vec2(1.0, 0.0));
        assert!(w.faces_view());
        assert!((w.foot - (middle + vec2(64.0, -40.0))).length() < 1e-3, "{w:?}");
        // On the screen where the unmirrored one is, mirrored about the middle.
        let (a, b) = (crate::grid::project(w.seen_at(0.3, 0.6) - middle), crate::grid::project(plain.seen_at(0.3, 0.6) - middle));
        assert!((a - vec2(-b.x, b.y)).length() < 1e-3, "{a} {b}");
    }

    /// A round tower 88 px across, 120 px high, its cone 1.75 steep, a door at 38 degrees (toward
    /// the view), windows at 38, 90 and 200 degrees.
    fn tower() -> BuildingShape {
        let opening = |angle: f32, sill: f32, size: [f32; 2]| Opening { angle, sill, size, picture: TextureRef::new(if sill > 0.0 { "win" } else { "door" }, angle as u32), ..Default::default() };
        BuildingShape {
            uneven: Some(0.0),
            round: true,
            roof: RoofKind::Cone,
            height: 120.0,
            pitch: 1.75,
            overhang: 8.0,
            base: TextureRef::new("b", 0),
            base_height: 12.0,
            openings: vec![opening(38.0, 0.0, [30.0, 46.0]), opening(38.0, 70.0, [24.0, 24.0]), opening(90.0, 70.0, [24.0, 24.0]), opening(200.0, 70.0, [24.0, 24.0])],
            ..shape(RoofKind::Cone)
        }
    }

    #[test]
    fn a_round_tower_stands_in_its_hitbox_under_its_cone() {
        let b = build(&tower(), [88.0, 88.0], &plain);
        let (lo, hi) = bounds(&b.model);
        // The cone's eaves reach 8 px past the round walls; nothing reaches the hitbox's corners.
        assert!((hi.x - (44.0 + 8.0) / U).abs() < 0.01 && (lo.z + (44.0 + 8.0) / U).abs() < 0.01, "{lo} {hi}");
        assert!(lo.y.abs() < 1e-4);
        assert!(b.model.vertices.iter().all(|v| v.pos.x.hypot(v.pos.z) < (44.0 + 8.0) / U + 0.01), "all within the eaves' circle");
        // Its point: 120 px of wall and 1.75 x the radius above it.
        assert!((b.height - (120.0 + 1.75 * 44.0)).abs() < 0.01, "{}", b.height);
        assert!(b.model.vertices.len() < u16::MAX as usize && b.model.indices.iter().all(|&i| (i as usize) < b.model.vertices.len()));
        assert!(b.model.vertices.iter().all(|v| (0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y) && (v.normal.length() - 1.0).abs() < 1e-3));
        // The walls' normals point out of the curve, level.
        let wall: Vec<&SkinVertex> = b.model.vertices.iter().filter(|v| (v.pos.x.hypot(v.pos.z) - 44.0 / U).abs() < 1e-3 && v.pos.y > 0.5 && v.pos.y < 3.0).collect();
        assert!(wall.len() > 100 && wall.iter().all(|v| v.normal.y.abs() < 1e-3 && vec2(v.normal.x, v.normal.z).dot(vec2(v.pos.x, v.pos.z).normalize()) > 0.99));
        // A dome as high; a flat roof at the walls' top; a gable roof asked of a round one is a cone.
        let dome = build(&BuildingShape { roof: RoofKind::Dome, ..tower() }, [88.0, 88.0], &plain);
        assert!((dome.height - (120.0 + 1.75 * 44.0)).abs() < 0.01, "{}", dome.height);
        let flat = build(&BuildingShape { roof: RoofKind::Flat, ..tower() }, [88.0, 88.0], &plain);
        assert!((flat.height - (120.0 + BOARD * U)).abs() < 0.01, "{}", flat.height);
        let gable = build(&BuildingShape { roof: RoofKind::Gable, ..tower() }, [88.0, 88.0], &plain);
        assert_eq!(gable.model.vertices.len(), b.model.vertices.len());
        // An ellipse: as wide and deep as its hitbox, the point over the narrower side.
        let oval = build(&tower(), [128.0, 80.0], &plain);
        let (lo, hi) = bounds(&oval.model);
        assert!((hi.x - (64.0 + 8.0) / U).abs() < 0.01 && (hi.z - (40.0 + 8.0) / U).abs() < 0.01, "{lo} {hi}");
        assert!((oval.height - (120.0 + 1.75 * 40.0)).abs() < 0.01, "{}", oval.height);
        // Joins mean nothing to it.
        let joined = BuildingShape { joins: vec![crate::defs::Join { prop: "hall".into(), at: [88.0, 0.0] }], ..tower() };
        let other = |_: &str| Some((shape(RoofKind::Gable), [160.0, 128.0]));
        assert_eq!(build_joined(&joined, [88.0, 88.0], None, 0, &plain, &other).model.vertices.len(), b.model.vertices.len());
    }

    #[test]
    fn a_round_towers_door_and_windows_sit_at_their_angles() {
        let s = tower();
        let b = build(&s, [88.0, 88.0], &plain);
        // The door's picture (the atlas's cell after the six of walls and roofs): its corners at
        // 38 degrees round, out of the wall over the plinth, 46 px high.
        let atlas_cell = |k: usize| {
            let (atlas, _, _) = atlas_for(&s, &plain);
            let (r, _) = atlas.cells[k];
            let (aw, ah) = (atlas.size.x, atlas.size.y);
            move |uv: Vec2| uv.x * aw >= r.x - 0.01 && uv.x * aw <= r.x + r.w + 0.01 && uv.y * ah >= r.y - 0.01 && uv.y * ah <= r.y + r.h + 0.01
        };
        let in_door = atlas_cell(6);
        let door: Vec<&SkinVertex> = b.model.vertices.iter().filter(|v| in_door(v.uv)).collect();
        assert!(!door.is_empty());
        for v in &door {
            let a = v.pos.x.atan2(v.pos.z).to_degrees();
            // (30 px of arc on a 45.5 px radius: 19 degrees each way.)
            assert!((a - 38.0).abs() < 19.5, "{a}");
            assert!((v.pos.x.hypot(v.pos.z) - (44.0 / U + PLINTH + PROUD)).abs() < 1e-3);
            assert!(v.pos.y < 46.0 / U + 1e-4);
        }
        let mean = door.iter().fold(Vec3::ZERO, |a, v| a + v.pos) / door.len() as f32;
        assert!((mean.x.atan2(mean.z).to_degrees() - 38.0).abs() < 0.5, "{mean}");
        // The east window: its middle due east, 70 to 94 px up, facing east.
        let in_east = atlas_cell(8);
        let east: Vec<&SkinVertex> = b.model.vertices.iter().filter(|v| in_east(v.uv)).collect();
        let mean = east.iter().fold(Vec3::ZERO, |a, v| a + v.pos) / east.len() as f32;
        assert!(mean.z.abs() < 0.01 && mean.x > 44.0 / U, "{mean}");
        assert!(east.iter().all(|v| v.pos.y >= 70.0 / U - 1e-4 && v.pos.y <= 94.0 / U + 1e-4 && v.normal.x > 0.9));
        // On the map, standing south: the door faces the view, out toward the south-east.
        let placed = Placed { shape: &s, hitbox: [88.0, 88.0], feet: vec2(400.0, 300.0), facing: crate::entity::Facing::Down };
        let doors = placed.doors();
        assert_eq!(doors.len(), 1);
        let a = 38f32.to_radians();
        assert!((doors[0].out - vec2(a.sin(), a.cos())).length() < 1e-4 && (doors[0].at - (vec2(400.0, 256.0) + vec2(a.sin(), a.cos()) * 44.0)).length() < 1e-3, "{:?}", doors[0]);
        // The window at 200 degrees (north, a little west) is on the far side.
        let faces: Vec<bool> = placed.windows().map(|w| w.faces_view()).collect();
        assert_eq!(faces, [true, true, false]);
        // The line of sight through the door's middle meets the door; one beside the tower and
        // one past its hitbox's corner meet nothing.
        let mid = doors[0].at - Vec2::splat(20.0) * LIFT;
        assert!(placed.sight(mid).is_some_and(|h| h.door.is_some()), "{:?}", placed.sight(mid));
        for corner in [vec2(357.0, 213.0), vec2(443.0, 213.0), vec2(357.0, 299.0), vec2(443.0, 299.0)] {
            // (The hitbox's corners as the view shows the ground there: no wall stands on them,
            // and the corners on the far side are behind the tower.)
            let seen = placed.span_at(corner);
            assert!(seen.is_none_or(|(lo, _)| lo > 0.0), "{corner}: {seen:?}");
        }
        // Ground just north of the hitbox's north-east corner: the same building as a box hides
        // it, the round one doesn't.
        let boxed = BuildingShape { round: false, ..s.clone() };
        let g = vec2(430.0, 205.0);
        assert!(Placed { shape: &boxed, ..placed }.hides(g) && !placed.hides(g));
        // Placed mirrored the door is on the other side (south-east stays toward the view: its
        // way out is the plain one's x and y swapped, about the middle), and is found there.
        let door = doors[0];
        let mirrored_mid = placed.mirror_point(mid);
        let hit = placed.sight_at(mirrored_mid, true).and_then(|h| h.door).expect("the mirrored door is found where it is drawn");
        assert!((hit.out - vec2(door.out.y, door.out.x)).length() < 1e-4 && (hit.at - placed.mirror_point(door.at)).length() < 1e-3, "{hit:?}");
        assert!(placed.sight_at(mid, false).is_some_and(|h| h.door.is_some()));
        // (Not at the plain door's place, which is the mirrored building's own wall now: a point
        // a tower's width off the middle stays clear.)
        assert!(!placed.sight_at(vec2(400.0, 100.0), true).is_some_and(|h| h.door.is_some()));
    }

    #[test]
    fn a_door_set_into_a_round_wall_opens_it_and_stands_straight_at_the_back() {
        // The tower's door due south, 10 px into the wall.
        let mut s = tower();
        s.openings[0] = Opening { angle: 0.0, depth: 10.0, ..s.openings[0].clone() };
        let b = build(&s, [88.0, 88.0], &plain);
        let (atlas, _, _) = atlas_for(&s, &plain);
        let in_cell = |k: usize, uv: Vec2| {
            let (r, _) = atlas.cells[k];
            let (aw, ah) = (atlas.size.x, atlas.size.y);
            uv.x * aw >= r.x - 0.01 && uv.x * aw <= r.x + r.w + 0.01 && uv.y * ah >= r.y - 0.01 && uv.y * ah <= r.y + r.h + 0.01
        };
        // The door: flat across the back, 10 px in from the wall's face, 30 x 46 px, facing south.
        let door: Vec<&SkinVertex> = b.model.vertices.iter().filter(|v| in_cell(6, v.uv)).collect();
        assert_eq!(door.len(), 4);
        for v in &door {
            assert!((v.pos.z - 34.0 / U).abs() < 1e-4 && (v.pos.x.abs() - 15.0 / U).abs() < 1e-4, "{}", v.pos);
            assert!(v.pos.y.abs() < 1e-4 || (v.pos.y - 46.0 / U).abs() < 1e-4, "{}", v.pos);
            assert!((v.normal - Vec3::Z).length() < 1e-4);
        }
        // Nothing of the wall, its base or the plinth's top stands in the opening below the door's
        // top, in front of the door; its sides and top are lined with the wall.
        let (wall, base, top) = (CELLS.0, CELLS.3, CELLS.5);
        for v in b.model.vertices.iter().filter(|v| v.pos.z > 30.0 / U && v.pos.x.abs() < 14.0 / U && v.pos.y < 3.0) {
            assert!(!in_cell(base, v.uv) && !in_cell(top, v.uv), "{}", v.pos);
            if in_cell(wall, v.uv) {
                assert!(v.pos.y >= 46.0 / U - 1e-4, "{}", v.pos);
            }
        }
        let sides = b.model.vertices.iter().filter(|v| in_cell(wall, v.uv) && v.pos.y < 40.0 / U && (v.pos.x.abs() - 15.0 / U).abs() < 0.05 && v.pos.z > 33.0 / U).count();
        assert!(sides >= 8, "{sides}");
        // A door on the wall's face (no depth) is still bent along it, the opening closed.
        let flat = build(&tower(), [88.0, 88.0], &plain);
        assert!(flat.model.vertices.iter().filter(|v| in_cell(6, v.uv)).count() > 4);
        // Picked where it is drawn: the line of sight through its middle meets it.
        let placed = Placed { shape: &s, hitbox: [88.0, 88.0], feet: vec2(400.0, 300.0), facing: crate::entity::Facing::Down };
        let doors = placed.doors();
        assert!(doors.len() == 1 && doors[0].depth == 10.0, "{doors:?}");
        let mid = vec2(400.0, 300.0 - 10.0) - Vec2::splat(20.0) * LIFT;
        assert!(placed.sight(mid).is_some_and(|h| h.door.is_some()), "{:?}", placed.sight(mid));
        // Written only when given.
        let text = ron::to_string(&tower()).unwrap();
        assert!(!text.contains("depth"), "{text}");
        assert!(ron::to_string(&s).unwrap().contains("depth:10.0"));
    }

    #[test]
    fn a_round_towers_panes_light_where_its_windows_are_drawn_on_every_turn() {
        use crate::entity::Facing;
        let s = tower();
        let hitbox = [96.0, 80.0];
        let model = build(&s, hitbox, &plain).model;
        let (atlas, first, _) = atlas_for(&s, &plain);
        for facing in [Facing::Down, Facing::Left, Facing::Right, Facing::Up] {
            let placed = Placed { shape: &s, hitbox, feet: vec2(400.0, 300.0), facing };
            for (k, w) in (1..).zip(placed.windows()) {
                // The window's corners in the model, on the map as the building stands and where
                // the view shows them.
                let (r, _) = atlas.cells[first + k];
                let (aw, ah) = (atlas.size.x, atlas.size.y);
                let corner = |u: f32, v: f32| vec2((r.x + u * r.w) / aw, (r.y + (1.0 - v) * r.h) / ah);
                for (across, up) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let v = model.vertices.iter().find(|v| (v.uv - corner(across, up)).length() < 1e-5).unwrap_or_else(|| panic!("{facing:?} {k}: no corner {across} {up}"));
                    let drawn = placed.to_map(vec2(v.pos.x, v.pos.z) * U) - Vec2::splat(v.pos.y * U) * LIFT;
                    // (The pane is flat, touching the curve at its middle: at its edges it stands
                    // out of the bent window by what the curve falls away, a pixel or two.)
                    assert!((drawn - w.seen_at(across, up)).length() < 2.5, "{facing:?} {k}: {drawn} {}", w.seen_at(across, up));
                }
                // Its light lies outside the walls, in front of it.
                let q = placed.to_local(w.light(1.0).pos);
                assert!((q.x / 48.0).hypot(q.y / 40.0) > 1.2, "{facing:?} {k}");
            }
            // The south-east facing window and the east one face the view standing south; turned,
            // the far one comes round.
            let shown: Vec<bool> = placed.windows().map(|w| w.faces_view()).collect();
            assert_eq!(shown.len(), 3, "{facing:?}");
        }
    }

    #[test]
    fn a_house_without_the_round_fields_writes_none_of_them() {
        let old: BuildingShape = ron::from_str("(height: 64.0, openings: [(side: East, at: 40.0, picture: (texture: \"w\", frame: 1))])").unwrap();
        assert!(!old.round && old.openings[0].angle == 0.0 && old.openings[0].size == [24.0, 32.0]);
        let text = ron::to_string(&old).unwrap();
        assert!(!text.contains("round") && !text.contains("angle"), "{text}");
        let tower = BuildingShape { round: true, roof: RoofKind::Dome, openings: vec![Opening { angle: 135.0, ..old.openings[0].clone() }], ..old };
        let text = ron::to_string(&tower).unwrap();
        assert!(text.contains("round:true") && text.contains("angle:135.0") && text.contains("roof:Dome"), "{text}");
        assert_eq!(ron::from_str::<BuildingShape>(&text).unwrap(), tower);
        // A box building asked for a round roof gets a hip one.
        assert_eq!(roof_of(&BuildingShape { roof: RoofKind::Cone, ..BuildingShape::default() }), RoofKind::Hip);
        assert_eq!(roof_of(&BuildingShape { round: true, roof: RoofKind::Shed, ..BuildingShape::default() }), RoofKind::Cone);
        assert_eq!(roof_of(&BuildingShape { round: true, roof: RoofKind::Flat, ..BuildingShape::default() }), RoofKind::Flat);
    }

    /// A door zone belongs to the house whose front wall it stands in or before, the nearer of two
    /// close ones; a zone out in the open to none.
    #[test]
    fn a_door_zone_leads_into_the_house_it_stands_at() {
        use gfx::math::Rect;
        let ts = 32.0;
        // Two houses side by side, a tile apart: 4 x 3 tiles each.
        let houses = [Rect::new(0.0, 0.0, 128.0, 96.0), Rect::new(160.0, 0.0, 128.0, 96.0)];
        // In the front wall's row of the first, before the second's door, in the gap (nearer the second).
        assert_eq!(door_owner(&houses, Rect::new(32.0, 64.0, 32.0, 32.0), ts), Some(0));
        assert_eq!(door_owner(&houses, Rect::new(192.0, 96.0, 32.0, 32.0), ts), Some(1));
        assert_eq!(door_owner(&houses, Rect::new(140.0, 40.0, 16.0, 16.0), ts), Some(1));
        // Two tiles out in front: nobody's door.
        assert_eq!(door_owner(&houses, Rect::new(32.0, 160.0, 32.0, 32.0), ts), None);
        assert_eq!(door_owner(&[], Rect::new(0.0, 0.0, 32.0, 32.0), ts), None);
    }

    /// The windows go dark only when an inside was left with every light out and none with a light;
    /// never seen, or seen lit, they glow by the hour.
    #[test]
    fn windows_go_dark_only_when_the_lights_inside_were_left_out() {
        assert!(!windows_dark([]));
        assert!(!windows_dark([None]));
        assert!(!windows_dark([Some(true)]));
        assert!(windows_dark([Some(false)]));
        assert!(windows_dark([Some(false), None]));
        assert!(!windows_dark([Some(false), Some(true)]));
    }

    #[test]
    fn a_lit_window_glows_warm_in_its_glass_and_its_frame_goes_dim() {
        let glass = Color::from_rgba(128, 166, 192, 255);
        let frame = Color::from_rgba(84, 68, 52, 255);
        let mut img = Image::gen_image_color(2, 1, glass);
        img.set_pixel(1, 0, frame);
        let lit = lit_picture(&img);
        let (g, f) = (lit.get_pixel(0, 0), lit.get_pixel(1, 0));
        // The glass: warm (red over green over blue) and brighter than it was; the frame darker.
        assert!(g.r > 0.95 && g.r > g.g && g.g > g.b + 0.2, "{g:?}");
        assert!(g.r + g.g + g.b > glass.r + glass.g + glass.b, "{g:?}");
        assert!(f.r < frame.r && f.r > f.b && f.a == 1.0, "{f:?}");
        // Stained glass keeps its colours, at full brightness; the stones around go dark.
        let (blue, red, stone) = (Color::from_rgba(40, 80, 200, 255), Color::from_rgba(190, 40, 40, 255), Color::from_rgba(130, 115, 95, 255));
        let mut img = Image::gen_image_color(3, 1, blue);
        img.set_pixel(1, 0, red);
        img.set_pixel(2, 0, stone);
        let lit = lit_picture(&img);
        let (b, r, s) = (lit.get_pixel(0, 0), lit.get_pixel(1, 0), lit.get_pixel(2, 0));
        assert!(b.b > 0.8 && b.b > b.r + 0.3 && b.b > b.g + 0.2, "{b:?}");
        assert!(r.r > 0.95 && r.r > r.g + 0.3 && r.r > r.b + 0.3, "{r:?}");
        assert!(s.r < stone.r * 0.5, "{s:?}");
    }

    /// A round room 192 by 160 px, its wall 16 thick and 48 high, a doorway 32 wide and 40 high
    /// at 45 degrees (south-east, toward the view), a window inside at 200 degrees.
    fn room() -> BuildingShape {
        let opening = |angle: f32, sill: f32, size: [f32; 2]| Opening { angle, sill, size, picture: TextureRef::new(if sill > 0.0 { "win" } else { "door" }, 0), ..Default::default() };
        BuildingShape { uneven: Some(0.0), round: true, room_wall: ROOM_WALL, height: ROOM_HEIGHT, wall: TextureRef::new("w", 0), openings: vec![opening(45.0, 0.0, [32.0, 40.0]), opening(200.0, 16.0, [24.0, 24.0])], ..Default::default() }
    }

    #[test]
    fn a_round_room_is_a_ring_of_sectors_whole_and_as_kerbs() {
        let s = room();
        let hitbox = [192.0, 160.0];
        let b = build_joined(&s, hitbox, None, 0, &plain, &|_: &str| None);
        let m = &b.model;
        let sectors = room_sectors(hitbox).len() - 1;
        // (About a tile of wall each: 176 px across on average, 553 px round.)
        assert!((16..=19).contains(&sectors), "{sectors}");
        assert_eq!(m.parts.len(), 2 * sectors);
        assert_eq!(b.height, 48.0);
        assert_eq!(m.parts.last().unwrap().end as usize, m.indices.len(), "every face is in a part");
        let (rx, rz, t) = (96.0 / U, 80.0 / U, 16.0 / U);
        let ring = |p: Vec3| ((p.x / rx).hypot(p.z / rz), (p.x / (rx - t)).hypot(p.z / (rz - t)));
        for (k, part) in m.parts.iter().enumerate() {
            let pts: Vec<Vec3> = m.indices[part.start as usize..part.end as usize].iter().map(|&i| m.vertices[i as usize].pos).collect();
            assert!(!pts.is_empty(), "part {k}");
            let top = pts.iter().map(|p| p.y).fold(0.0, f32::max);
            for p in &pts {
                // In the ring (a window a little in from its inner face), no roof over it.
                let (out, inn) = ring(*p);
                assert!(out <= 1.0 + 1e-3 && inn >= 1.0 - 0.02, "part {k}: {p} {out} {inn}");
            }
            if k % 2 == 0 {
                assert!((top - 48.0 / U).abs() < 1e-4, "a whole sector: {top}");
            } else {
                assert!((top - crate::grid::STUB / U).abs() < 1e-4, "a kerb: {top}");
                // (In from the whole wall on every side.)
                assert!(pts.iter().all(|p| ring(*p).0 < 1.0 - 1e-4 && ring(*p).1 > 1.0 + 1e-4), "part {k}");
            }
        }
        // The doorway: no wall under its top where it goes through (the wall above it stays).
        let a = 45f32.to_radians();
        let (mx, mz) = (rx - t / 2.0, rz - t / 2.0);
        // (Along the line out through its middle, 12 px either side: the doorway is 32 wide on the
        // wall's middle line, 28 on its inner face.)
        let axis = vec2(a.sin() * mx, a.cos() * mz).normalize();
        let gap: Vec<Vec3> = m.vertices.iter().map(|v| v.pos).filter(|p| vec2(p.x, p.z).perp_dot(axis).abs() < 12.0 / U && vec2(p.x, p.z).dot(axis) > 0.0).collect();
        assert!(!gap.is_empty() && gap.iter().all(|p| p.y >= 40.0 / U - 1e-4), "the doorway is open below its top");
        assert!(gap.iter().any(|p| (p.y - 48.0 / U).abs() < 1e-4), "the wall goes on above the doorway");
    }

    #[test]
    fn a_round_rooms_ring_stops_at_its_wall_and_lets_through_its_doorway() {
        let s = room();
        let placed = Placed { shape: &s, hitbox: [192.0, 160.0], feet: vec2(320.0, 400.0), facing: crate::entity::Facing::Down };
        let ring = placed.ring(false).unwrap();
        // The middle at (320, 320); the wall from 96 to 80 px out east to west and north to south.
        assert_eq!(ring.outer, gfx::math::Rect::new(224.0, 240.0, 192.0, 160.0));
        let walker = |x: f32, y: f32| gfx::math::Rect::new(x - 10.0, y - 12.0, 20.0, 12.0);
        assert!(ring.overlaps(walker(320.0 + 88.0, 326.0)), "the east wall stops");
        assert!(!ring.overlaps(walker(320.0, 326.0)), "inside is free");
        assert!(!ring.overlaps(walker(320.0 + 120.0, 326.0)), "outside is free");
        // The doorway's middle, through the wall.
        let (door, out, w) = ring.doors[0];
        assert_eq!(w, 32.0);
        assert!(out.x > 0.5 && out.y > 0.5, "{out}");
        for step in [-24.0, -16.0, -8.0, 0.0, 8.0] {
            let p = door + out * step;
            assert!(!ring.overlaps(walker(p.x, p.y + 6.0)), "the doorway at {step}");
        }
        assert!(ring.overlaps(walker(door.x + out.y * 30.0 - out.x * 8.0, door.y - out.x * 30.0 - out.y * 8.0 + 6.0)), "beside the doorway is wall");
        assert!(ring.crossed(vec2(320.0, 320.0), vec2(320.0, 420.0)) && !ring.crossed(vec2(320.0, 320.0), door + out * 20.0));
        // Planning: the inside is free, the wall's tiles are not; this doorway, at a slant and
        // narrow, lets no route through (the tiles beside a diagonal step through it are wall).
        let tiles = ring.covered_tiles(32.0);
        assert!(!tiles.contains(&(10, 10)) && tiles.contains(&(12, 10)) && tiles.contains(&(7, 10)), "{tiles:?}");
        assert!(tiles.contains(&(11, 11)) || tiles.contains(&(12, 12)) || (tiles.contains(&(12, 11)) && tiles.contains(&(11, 12))), "{tiles:?}");
        // One to the south on a column of tiles' middle does: its tiles from outside to inside.
        let south = BuildingShape { openings: vec![Opening { angle: 0.0, size: [40.0, 40.0], ..Default::default() }], ..s.clone() };
        let ring = Placed { shape: &south, feet: vec2(336.0, 400.0), ..placed }.ring(false).unwrap();
        let tiles = ring.covered_tiles(32.0);
        assert!([(10, 13), (10, 12), (10, 11)].iter().all(|t| !tiles.contains(t)) && tiles.contains(&(9, 12)) && tiles.contains(&(11, 12)), "{tiles:?}");
        // Mirrored, the doorway is too (south-east stays south-east), and the sectors follow.
        let mirrored = placed.ring(true).unwrap();
        assert!((mirrored.doors[0].1 - vec2(out.y, out.x)).length() < 1e-4);
        assert_eq!(mirrored.outer, gfx::math::Rect::new(240.0, 224.0, 160.0, 192.0));
        let sectors = placed.sectors(false);
        assert_eq!(sectors.len(), room_sectors([192.0, 160.0]).len() - 1);
        // (The first runs east from the south: under the middle, along the south wall.)
        assert!(sectors[0].x >= 319.0 && sectors[0].bottom() <= 400.5 && sectors[0].y >= 375.0, "{:?}", sectors[0]);
        // Rooms pick no doors, light no windows, hide nothing.
        assert!(placed.doors().is_empty() && placed.windows().next().is_none() && placed.sight(vec2(320.0, 320.0)).is_none() && !placed.hides(vec2(320.0, 300.0)));
    }

    /// A style with everything built onto the walls.
    fn full_style() -> BuildingStyleDef {
        let t = |n: &str| TextureRef::new(n, 0);
        BuildingStyleDef {
            walls: vec![t("stone"), t("brick")],
            upper_walls: vec![t("daub")],
            roofs: vec![t("slate"), t("clay")],
            storey_from: 50.0,
            storey_out: 6.0,
            frame: crate::defs::TimberFrame::Upper,
            timber: t("timber"),
            stone: t("rubble"),
            foot_stones: 1.0,
            corner_stones: true,
            buttresses: 1.0,
            patches: vec![t("patch")],
            ivy_picture: t("ivy"),
            ivy: 1.0,
            framed: vec![t("win")],
            shutters: vec![t("boards")],
            window: t("small_window"),
            dormers: 100.0,
            turrets: 1.0,
            bay_windows: 1.0,
            porches: 1.0,
            chimneys: 2.0,
            rafters: true,
            ..BuildingStyleDef::fresh("full")
        }
    }

    /// A house high enough for two storeys, with windows, a door and a chimney.
    fn high_house() -> BuildingShape {
        let win = |side, at, sill| Opening { side, at, picture: TextureRef::new("win", 0), size: [20.0, 22.0], sill, ..Default::default() };
        BuildingShape {
            style: "full".into(),
            height: 94.0,
            openings: vec![win(WallSide::South, 40.0, 18.0), win(WallSide::South, 40.0, 60.0), win(WallSide::East, 60.0, 60.0), Opening { side: WallSide::South, at: 90.0, picture: TextureRef::new("door", 0), size: [24.0, 40.0], sill: 0.0, ..Default::default() }],
            chimneys: vec![crate::defs::Chimney { at: [40.0, 60.0], picture: TextureRef::default(), size: [12.0, 12.0], rise: 14.0 }],
            wall: TextureRef::new("w", 0),
            roof_picture: TextureRef::new("r", 0),
            ..Default::default()
        }
    }

    fn at_place(s: &BuildingShape, hitbox: [f32; 2], style: Option<&BuildingStyleDef>, feet: Vec2) -> Built {
        build_joined(s, hitbox, style, seed("house", Some(feet)), &plain, &|_| None)
    }

    fn mesh_of(b: &Built) -> Vec<(Vec3, Vec2)> {
        b.model.vertices.iter().map(|v| (v.pos, v.uv)).collect()
    }

    #[test]
    fn a_house_looks_the_same_every_time_and_another_place_makes_another() {
        let s = shape(RoofKind::Gable);
        let s = BuildingShape { uneven: None, ..s };
        for style in [None, Some(full_style())] {
            let at = |x: f32| at_place(&s, [192.0, 160.0], style.as_ref(), vec2(x, 640.0));
            assert_eq!(mesh_of(&at(320.0)), mesh_of(&at(320.0)));
            assert_ne!(mesh_of(&at(320.0)), mesh_of(&at(352.0)));
        }
        // Its id says its prop and its place.
        let id = place_id("house", vec2(320.0, 640.0));
        assert_eq!((prop_of(&id), place_of(&id)), (Some("house"), Some(vec2(320.0, 640.0))));
        assert_eq!((prop_of(&model_id("house")), place_of(&model_id("house"))), (Some("house"), None));
        assert_ne!(seed("house", None), seed("house", Some(vec2(0.0, 32.0))));
    }

    #[test]
    fn without_a_style_a_building_is_uneven_and_nothing_is_built_onto_it() {
        let straight = at_place(&shape(RoofKind::Gable), [192.0, 160.0], None, vec2(320.0, 640.0));
        let natural = at_place(&BuildingShape { uneven: None, ..shape(RoofKind::Gable) }, [192.0, 160.0], None, vec2(320.0, 640.0));
        let (a, b) = (bounds(&straight.model), bounds(&natural.model));
        // Its corners move, but no further than a wall leans and bulges.
        assert!((a.0 - b.0).length() > 0.02 && (a.0 - b.0).abs().max_element() < 0.6 && (a.1 - b.1).abs().max_element() < 0.6, "{a:?} {b:?}");
        // Its foot stays where it is walked round.
        assert!(natural.model.vertices.iter().filter(|v| v.pos.y < 0.02).all(|v| v.pos.x.abs() < 3.2 && v.pos.z.abs() < 2.7));
        let unknown = Database { props: vec![], ..Default::default() };
        assert!(style_of(&unknown, &BuildingShape { style: "gone".into(), ..Default::default() }).is_none());
    }

    #[test]
    fn an_uneven_wall_never_comes_through_its_windows() {
        // (Its top well below the eaves, which hang out before the wall.)
        let wide = crate::defs::Opening { at: 96.0, size: [48.0, 32.0], sill: 12.0, picture: TextureRef::new("win", 0), ..Default::default() };
        let s = BuildingShape { uneven: Some(1.5), openings: vec![wide], ..shape(RoofKind::Gable) };
        for k in 0..80 {
            let b = at_place(&s, [192.0, 160.0], None, vec2(320.0 + 32.0 * k as f32, 640.0));
            let p = &b.panes[0];
            let (across, up) = (p.corners[1] - p.corners[0], p.corners[2] - p.corners[0]);
            for v in &b.model.vertices {
                let d = v.pos - p.corners[0];
                // (Its sides are no right angle: a crooked window.)
                let (a, b) = (up.cross(p.out), across.cross(p.out));
                let (u, w, out) = (d.dot(a) / across.dot(a), d.dot(b) / up.dot(b), d.dot(p.out));
                assert!(!((0.02..0.98).contains(&u) && (0.02..0.98).contains(&w) && (0.03..0.4).contains(&out)), "place {k}: the wall stands {out} before the window at {u}, {w}");
            }
        }
    }

    #[test]
    fn a_door_sits_in_its_wall_with_the_walls_thickness_round_it() {
        // (In the middle of the south wall, which stands at 2.5.)
        for arched in [false, true] {
            let door = crate::defs::Opening { at: 96.0, size: [24.0, 40.0], picture: TextureRef::new("door", 0), arched, ..Default::default() };
            let s = BuildingShape { uneven: Some(1.5), openings: vec![door], ..shape(RoofKind::Gable) };
            let back = 2.5 - doorway::DEEP;
            for k in 0..40 {
                let b = at_place(&s, [192.0, 160.0], None, vec2(320.0 + 32.0 * k as f32, 640.0));
                let south: Vec<Vec3> = b.model.vertices.iter().map(|v| v.pos).filter(|p| (2.0..3.2).contains(&p.z) && (0.2..1.24).contains(&p.y)).collect();
                // Nothing of the wall stands before the door...
                let before = south.iter().find(|p| p.x.abs() < 0.3 && p.y < 0.8 && p.z > back + 0.02);
                assert!(before.is_none(), "place {k}: {before:?} stands before the door");
                // ... and its edge comes out from the door to the wall, on either side.
                for side in [-1.0, 1.0] {
                    let edge = south.iter().filter(|p| (0.33..0.39).contains(&(p.x * side)) && p.y < 0.8).map(|p| p.z).fold(f32::MIN, f32::max);
                    assert!(edge > back + 0.04, "place {k}: the wall's edge at {edge}, the door at {back}");
                }
            }
        }
    }

    #[test]
    fn a_named_style_is_built_and_a_building_leaves_parts_of_it_out() {
        let db = Database { building_styles: vec![full_style()], ..Default::default() };
        let s = high_house();
        let style = style_of(&db, &s).expect("the style it names");
        let hitbox = [192.0, 160.0];
        let look = Look::of(&s, hitbox, Some(style), 7);
        assert!(look.storey.is_some() && look.turret.is_some() && look.buttresses && look.ivy && look.porch && look.dormers == 2, "a wide high house has it all");
        assert_eq!((look.upper.texture.as_str(), look.gable.texture.as_str()), ("daub", "daub"));
        let whole = at_place(&s, hitbox, Some(style), vec2(320.0, 640.0));
        let bare = at_place(&BuildingShape { without: vec![StylePart::Walls, StylePart::Storey, StylePart::Frame, StylePart::Stones, StylePart::Patches, StylePart::Ivy, StylePart::Shutters, StylePart::Dormers, StylePart::Turret, StylePart::BayWindow, StylePart::Porch, StylePart::Chimneys], ..s.clone() }, hitbox, Some(style), vec2(320.0, 640.0));
        assert!(whole.model.vertices.len() > bare.model.vertices.len() + 1000, "{} {}", whole.model.vertices.len(), bare.model.vertices.len());
        // Its dormers' and its turret's windows glow with its own.
        assert!(whole.panes.len() > bare.panes.len(), "{} {}", whole.panes.len(), bare.panes.len());
        // A low cottage has no second storey, a joined wing no turret.
        assert!(Look::of(&BuildingShape { height: 64.0, ..s.clone() }, hitbox, Some(style), 7).storey.is_none());
        assert!(Look::of(&BuildingShape { joins: vec![crate::defs::Join { prop: "hall".into(), at: [96.0, 160.0] }], ..s.clone() }, hitbox, Some(style), 7).turret.is_none());
        // How uneven it is the building may say itself.
        assert_eq!(Look::of(&BuildingShape { uneven: Some(0.2), ..s.clone() }, hitbox, Some(style), 7).uneven, 0.2);
    }

    #[test]
    fn a_building_keeps_the_roof_it_names_and_takes_its_styles_when_it_names_none() {
        let style = full_style();
        let named = high_house();
        let open = BuildingShape { roof_picture: TextureRef::default(), ..named.clone() };
        let roofs = |s: &BuildingShape, style: Option<&BuildingStyleDef>| -> std::collections::BTreeSet<String> { (0..60).map(|seed| Look::of(s, [192.0, 160.0], style, seed).roof.texture).collect() };
        let set = |ids: &[&str]| -> std::collections::BTreeSet<String> { ids.iter().map(|s| s.to_string()).collect() };
        assert_eq!(roofs(&named, Some(&style)), set(&["r"]));
        assert_eq!(roofs(&open, Some(&style)), style.roofs.iter().map(|r| r.texture.clone()).collect(), "from place to place one of each");
        // Without a style, and in one that has no roofs, there is nothing else to show.
        assert_eq!(roofs(&named, None), set(&["r"]));
        assert_eq!(roofs(&named, Some(&BuildingStyleDef { roofs: vec![], ..style.clone() })), set(&["r"]));
        assert_eq!(roofs(&open, None), set(&[""]));
        // Its walls are the style's either way.
        assert_ne!(Look::of(&named, [192.0, 160.0], Some(&style), 7).wall.texture, "w");
    }

    /// A sign on a house whose upper storey stands out hangs clear of it, on a south and on an east wall, whichever way the
    /// house is placed; below the storey it stays by the lower wall, on a straight house where it was put.
    #[test]
    fn what_hangs_on_a_wall_stands_clear_of_an_overhanging_storey() {
        use crate::decor::{Decor, DecorLayer};
        use crate::entity::Facing;
        let style = BuildingStyleDef { storey_from: 50.0, storey_out: 6.5, ..BuildingStyleDef::fresh("over") };
        let sign = crate::defs::PropDef { solid: false, hitbox: [32.0, 12.0], snap: 32, model: "sign_3d".into(), ..crate::defs::PropDef::fresh("sign") };
        assert!(hangs_on_wall(&sign));
        let house = |uneven: f32| crate::defs::PropDef { hitbox: [192.0, 160.0], building: Some(BuildingShape { style: "over".into(), uneven: Some(uneven), height: 94.0, overhang: 0.0, ..Default::default() }), ..crate::defs::PropDef::fresh("house") };
        for (uneven, flip, x) in [(0.0, false, 320), (1.0, false, 320), (1.0, false, 480), (1.0, true, 320), (1.0, true, 480)] {
            let mut db = Database { props: vec![house(uneven), sign.clone()], building_styles: vec![style.clone()], ..Default::default() };
            db.reindex();
            let mut map = crate::map::Map::new("m", 30, 30);
            let def = map.decor_slot("house");
            map.decor.push(Decor { def, x, y: 640, flip, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            let built = at_place(db.props[0].building.as_ref().unwrap(), [192.0, 160.0], Some(&style), vec2(x as f32, 640.0));
            let placed = Placed { shape: db.props[0].building.as_ref().unwrap(), hitbox: [192.0, 160.0], feet: vec2(x as f32, 640.0), facing: Facing::Down };
            let r = placed.footprint(flip);
            for (feet, facing) in [(vec2(r.x + 80.0, r.y + r.h), Facing::Down), (vec2(r.x + r.w - 6.0, r.y + 80.0 + 16.0), Facing::Right)] {
                let on = hung_on(&map, &db, &sign, facing, feet).expect("it hangs on the house");
                let far = |low, high| on.stands_out(Some(&style), 8.0, (low, high));
                // How far the house's own mesh comes out there.
                let mesh = |low: f32, high: f32| {
                    let near = built.model.vertices.iter().map(|v| (placed.to_map_flipped(vec2(v.pos.x, v.pos.z) * U, flip) - on.at, v.pos.y * U));
                    near.filter(|(p, y)| p.dot(vec2(on.out.y, -on.out.x)).abs() <= 12.0 && (low..=high).contains(y)).map(|(p, _)| p.dot(on.out)).fold(f32::MIN, f32::max)
                };
                let (upper, lower) = (far(39.0, 62.0), far(8.0, 34.0));
                // (The beams' ends under the storey reach 2 px further.)
                assert!(upper >= mesh(52.0, 62.0) - 1.0, "uneven {uneven} {facing:?} flip {flip}: {upper}, the wall {}", mesh(52.0, 62.0));
                assert!(upper > lower + 2.0, "{upper} {lower}");
                if uneven == 0.0 {
                    assert!((upper - 6.5).abs() < 0.5 && lower.abs() < 0.5, "{upper} {lower}");
                }
            }
            // Beside the house, before it and turned away from its walls: on none.
            for (feet, facing) in [(vec2(r.x - 20.0, r.y + r.h), Facing::Down), (vec2(r.x + 80.0, r.y + r.h + 20.0), Facing::Down), (vec2(r.x + 80.0, r.y + r.h), Facing::Up)] {
                assert!(hung_on(&map, &db, &sign, facing, feet).is_none());
            }
        }
        // A straight house without a style: where it was put.
        let straight = BuildingShape { uneven: Some(0.0), ..Default::default() };
        assert!(Look::of(&straight, [192.0, 160.0], None, 7).plain);
    }

    #[test]
    fn every_building_of_a_style_finds_its_pictures_on_a_shared_page() {
        let named = |id: &str, w: f32| crate::defs::PropDef { hitbox: [w, 160.0], building: Some(high_house()), ..crate::defs::PropDef::fresh(id) };
        let other = crate::defs::PropDef { building: Some(shape(RoofKind::Gable)), ..crate::defs::PropDef::fresh("shed") };
        let mut db = Database { props: vec![named("a", 192.0), named("b", 224.0), other], building_styles: vec![full_style()], ..Default::default() };
        for t in ["stone", "brick", "daub", "slate", "clay", "timber", "rubble", "patch", "ivy", "win", "door", "boards", "small_window", "w", "r"] {
            db.textures.push(crate::defs::TextureDef { image: format!("{t}.png"), frame_w: 64, frame_h: 64, scale: 1, ..crate::defs::TextureDef::fresh(t) });
        }
        let mut pages = Pages::of(&db);
        assert_eq!((pages.page_of("a"), pages.page_of("b"), pages.page_of("shed")), (Some(0), Some(0), Some(1)), "a page for each style");
        // Whatever a place chooses is on the page.
        for seed in 0..60 {
            let s = db.props[0].building.clone().unwrap();
            let look = Look::of(&s, [192.0, 160.0], Some(&db.building_styles[0]), seed);
            assert!(pages.has_all(0, &look.pictures(&s).0), "seed {seed}");
        }
        // One edited to show a new picture gets a page of its own; the others stay where they are.
        db.props[0].building.as_mut().unwrap().base = TextureRef::new("w", 0);
        let p = db.props[0].clone();
        pages.follow(&db, &[p]);
        assert_eq!((pages.page_of("a"), pages.page_of("b")), (Some(2), Some(0)));
        // Its picture: as large as the page says.
        let image = pages.image(0, 1, &|_| None);
        assert_eq!(image.bytes.len(), image.width as usize * image.height as usize * 4);
    }
}
