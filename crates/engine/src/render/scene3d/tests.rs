//! The tests that draw the scene, and of its camera and lamps.

use super::*;

/// Runs `f` on a thread with a graphics device of its own and a 320 x 240 screen, its view
/// round (176, 176); skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
fn on_gpu(f: impl FnOnce(iso::View) + Send + 'static) {
    let (w, h) = (320u32, 240u32);
    std::thread::spawn(move || {
        if let Err(e) = gfx::init_headless(w, h) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        gfx::begin_frame();
        f(iso::View { target: vec2(176.0, 176.0), scale: 1.0, screen: vec2(w as f32, h as f32) });
        gfx::end_frame();
    })
    .join()
    .unwrap();
}

/// A picture's pixel at screen point `s` (RGBA).
fn pixel(t: &Texture2D, v: &iso::View, s: Vec2) -> [i32; 4] {
    let img = t.get_texture_data();
    let (x, y) = ((s.x * img.width as f32 / v.screen.x) as usize, (s.y * img.height as f32 / v.screen.y) as usize);
    let k = (y * img.width as usize + x) * 4;
    [img.bytes[k], img.bytes[k + 1], img.bytes[k + 2], img.bytes[k + 3]].map(i32::from)
}

/// A card `h` high of one colour standing at `feet`, as a figure's pose is drawn.
fn figure(v: &iso::View, feet: Vec2, h: f32, colour: &Texture2D) {
    set_camera(&v.upright(feet));
    set_anchor(feet);
    card(colour, Rect::new(0.0, 0.0, 4.0, 4.0), Rect::new(feet.x - 8.0, feet.y - h, 16.0, h), false, WHITE, false);
}

fn colour(rgba: [u8; 4]) -> Texture2D {
    Texture2D::from_rgba8(4, 4, &[rgba; 16].concat())
}

/// The depth order's word keeps: a figure standing inside a box drawn before it (a peddler on
/// his sack) shows in front of the whole box, and of two cards at the same feet the later shows
/// (as the depth order drew them over each other).
#[test]
fn a_figure_inside_what_was_drawn_before_stays_in_front() {
    on_gpu(|v| {
        let (green, blue) = (colour([40, 220, 60, 255]), colour([30, 40, 230, 255]));
        begin(v, &[]);
        // A sack: a box 24 wide, 20 deep, 18 high round the feet; the figure stands in it.
        let feet = vec2(176.0, 176.0);
        set_anchor(feet);
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(feet.x - 12.0, feet.y - 16.0, 24.0, 20.0), 18.0, Color::new(0.9, 0.15, 0.1, 1.0));
        figure(&v, feet, 40.0, &green);
        // Two cards at the same feet elsewhere: the blue one drawn last.
        let other = vec2(240.0, 140.0);
        figure(&v, other, 30.0, &green);
        figure(&v, other, 30.0, &blue);
        finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
        let pic = last_picture().expect("a picture");
        let up = |f: Vec2, h: f32| v.to_screen(f) - vec2(0.0, h * iso::HEIGHT * v.upright_scale());
        // Low on the figure, where the sack's front face is: the figure.
        let low = pixel(&pic, &v, up(feet, 6.0));
        assert!(low[3] > 200 && low[1] > low[0] + 60, "the sack covers the figure standing in it: {low:?}");
        let top = pixel(&pic, &v, up(other, 15.0));
        assert!(top[3] > 200 && top[2] > top[1] + 60, "the card drawn first shows over the later one: {top:?}");
    });
}

/// What is faded over the hero (a see-through wall) is blended over what stands behind it,
/// once, instead of hiding it.
#[test]
fn a_faded_wall_shows_what_stands_behind_it() {
    on_gpu(|v| {
        let green = colour([40, 220, 60, 255]);
        begin(v, &[]);
        let behind = vec2(144.0, 164.0);
        figure(&v, behind, 40.0, &green);
        set_anchor(vec2(144.0, 188.0));
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 0.4));
        let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
        assert_eq!(stats.faded, 1);
        let pic = last_picture().expect("a picture");
        let p = pixel(&pic, &v, v.to_screen(behind) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale()));
        // (The wall's 0.4 of its red over the figure's green, which is in the wall's shadow: a faded wall still casts.)
        assert!(p[3] > 200 && p[1] > 60 && p[0] > 40, "the figure behind the faded wall isn't blended with it: {p:?}");
    });
}

/// What is drawn flat while the scene collects (an arrow, a spell flying) lands where it was
/// drawn, in the scene: hidden by a wall in front of what it belongs to, seen in the open.
#[test]
fn flat_drawing_lands_in_the_scene() {
    on_gpu(|v| {
        // A material as the hit flash's: kept as a silhouette (its colour where drawn).
        let flash = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams::default()).expect("a material");
        begin(v, &[(&flash, gfx::scene::Look::Silhouette)]);
        set_anchor(vec2(144.0, 188.0));
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
        let (behind, open, flashed) = (vec2(144.0, 164.0), vec2(240.0, 150.0), vec2(120.0, 120.0));
        for feet in [behind, open] {
            set_camera(&v.upright(feet));
            set_anchor(feet);
            draw_rectangle(feet.x - 6.0, feet.y - 30.0, 12.0, 12.0, Color::new(0.1, 0.3, 1.0, 1.0));
        }
        set_camera(&v.upright(flashed));
        set_anchor(flashed);
        gl_use_material(&flash);
        draw_rectangle(flashed.x - 6.0, flashed.y - 30.0, 12.0, 12.0, Color::new(1.0, 1.0, 0.2, 1.0));
        gl_use_default_material();
        let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
        assert!(stats.loose >= 3, "{stats:?}");
        let pic = last_picture().expect("a picture");
        let at = |f: Vec2| v.to_screen(f) - vec2(0.0, 24.0 * iso::HEIGHT * v.upright_scale());
        let (a, b, c) = (pixel(&pic, &v, at(open)), pixel(&pic, &v, at(behind)), pixel(&pic, &v, at(flashed)));
        assert!(a[3] > 200 && a[2] > a[0] + 100, "the square in the open isn't where it was drawn: {a:?}");
        assert!(b[3] > 200 && b[0] > b[2] + 30, "the square behind the wall shows through it: {b:?}");
        assert!(c[3] > 200 && c[0] > 200 && c[1] > 200 && c[2] < 100, "the flash's silhouette isn't drawn in its colour: {c:?}");
    });
}

/// The pixels a picture covers (alpha over a half, not a shadow's black), its width and its colours.
struct Cover {
    on: Vec<bool>,
    w: usize,
    rgba: Vec<u8>,
}

impl Cover {
    fn of(t: &Texture2D) -> Cover {
        let img = t.get_texture_data();
        Cover { on: img.bytes.chunks(4).map(|p| p[3] > 128 && p[..3].iter().map(|&c| c as u32).sum::<u32>() > 30).collect(), w: img.width as usize, rgba: img.bytes }
    }
    fn pixels(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.on.len()).filter(|&i| self.on[i]).map(|i| (i % self.w, i / self.w))
    }
    /// The first and last row and column covered.
    fn rows(&self) -> (usize, usize) {
        self.pixels().fold((usize::MAX, 0), |(lo, hi), (_, y)| (lo.min(y), hi.max(y)))
    }
    fn cols(&self) -> (usize, usize) {
        self.pixels().fold((usize::MAX, 0), |(lo, hi), (x, _)| (lo.min(x), hi.max(x)))
    }
    fn at(&self, x: usize, y: usize) -> [i32; 4] {
        let k = (y * self.w + x) * 4;
        [self.rgba[k], self.rgba[k + 1], self.rgba[k + 2], self.rgba[k + 3]].map(i32::from)
    }
}

/// A figure squashed flat by its bones (each scaled unevenly, as the blob template's Die
/// squashes an ooze into a puddle) has its normals turned up, toward the flat side, by the
/// figures' shader, not down toward the ground (then it went dark); the CPU's skinning agrees.
#[test]
fn a_squashed_figure_faces_up() {
    let m = Mat4::from_scale(vec3(1.0, 0.2, 1.0));
    let n = crate::model::skin_normal(&m, vec3(0.6, 0.8, 0.0));
    assert!(n.y > 0.95, "{n:?}");
    assert!((crate::model::skin_normal(&(Mat4::from_rotation_y(0.7) * Mat4::from_scale(Vec3::splat(3.0))), Vec3::X) - Mat4::from_rotation_y(0.7).transform_vector3(Vec3::X)).length() < 1e-5);
    assert!(crate::model::skin_normal(&Mat4::from_scale(vec3(-1.0, 1.0, 1.0)), Vec3::X).x < -0.99, "a mirror turns it with the mesh");
    on_gpu(move |_| {
        use crate::defs::{Appearance, Database};
        use crate::entity::Facing;
        let db = Database::default();
        let models = model::Models::load(&db, &|_| Err(std::io::Error::other("none")));
        let look = Appearance { model: crate::model::MANNEQUIN.into(), ..Default::default() };
        let gear = Default::default();
        let req = model::PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
        let live = models.pose_as(&db, &req, true).and_then(|c| c.live.clone()).expect("the live pose");
        // Seen from the front and above, round the box of what it draws.
        let (c, r) = ((live.lo + live.hi) / 2.0, (live.hi - live.lo).length() * 0.6);
        let view = glam::camera::rh::proj::opengl::orthographic(-r, r, -r, r, -10.0 * r, 10.0 * r) * glam::camera::rh::view::look_at_mat4(c + vec3(0.0, 1.0, 1.0).normalize() * 3.0 * r, c, Vec3::Y);
        // The mean of the normals' height over what is drawn.
        let up = |parts: &[model::LivePart]| {
            let [_, normal, _] = live_stills(&models, parts, live.scale, view, 96, 96).expect("the stills");
            let drawn: Vec<f32> = normal.get_image_data().iter().filter(|p| p[3] > 128).map(|p| p[1] as f32 / 255.0 * 2.0 - 1.0).collect();
            assert!(drawn.len() > 50, "the figure is drawn: {} pixels", drawn.len());
            drawn.iter().sum::<f32>() / drawn.len() as f32
        };
        let upright = up(&live.parts);
        let squashed: Vec<model::LivePart> = live.parts.iter().map(|p| model::LivePart::new(p.mesh.clone(), p.texture.clone(), p.bones.iter().map(|b| m * *b).collect())).collect();
        let flat = up(&squashed);
        assert!(flat > 0.5 && flat > upright + 0.2, "the squashed figure's normals: {flat:.2} up on average (standing: {upright:.2})");
    });
}

/// A skinned figure lands where its rendered pose's picture stood (the same pixels, nearly),
/// its hit flash is drawn in the flash's colour over it, sitting cuts it off below the part
/// drawn and lying lays it down along the ground; its bones went to the card.
#[test]
fn a_skinned_figure_stands_where_its_picture_stood() {
    on_gpu(|v| {
        use crate::defs::{Appearance, Database};
        use crate::entity::Facing;
        let db = Database::default();
        let assets = super::super::Assets { models: model::Models::load(&db, &|_| Err(std::io::Error::other("none"))), ..super::super::Assets::empty(32.0) };
        let models = &assets.models;
        let look = Appearance { model: crate::model::MANNEQUIN.into(), ..Default::default() };
        let gear = Default::default();
        let req = model::PoseReq { look: &look, gear: &gear, anim: "walk", time: 0.3, once: false, facing: Facing::Right, turn: 0, bust: false };
        let picture = models.pose_as(&db, &req, false).expect("the pose's picture");
        let live = models.pose_as(&db, &req, true).expect("the live pose");
        assert!(picture.live.is_none() && live.live.as_ref().is_some_and(|l| !l.parts.is_empty() && !l.parts[0].bones.is_empty()));
        let feet = vec2(176.0, 176.0);
        // One frame of the scene with what `draw` draws at the figure's feet.
        let frame = |draw: &dyn Fn()| {
            begin(v, &[]);
            set_camera(&v.upright(feet));
            set_anchor(feet);
            draw();
            let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
            (stats, last_picture().expect("a picture"))
        };
        let (_, card) = frame(&|| models.draw(&picture, feet, 1.0, WHITE));
        let (stats, skinned) = frame(&|| models.draw(&live, feet, 1.0, WHITE));
        assert_eq!((stats.figures, stats.cards), (1, 0), "{stats:?}");
        assert!(stats.bones > 0, "{stats:?}");
        let (a, b) = (Cover::of(&card), Cover::of(&skinned));
        let both = a.on.iter().zip(&b.on).filter(|(x, y)| **x && **y).count();
        let either = a.on.iter().zip(&b.on).filter(|(x, y)| **x || **y).count();
        assert!(either > 200, "the figure is (nearly) not drawn: {either} pixels");
        assert!(both as f32 / either as f32 > 0.7, "the skinned figure doesn't cover its picture's pixels: {both} of {either} (picture rows {:?} cols {:?}, skinned rows {:?} cols {:?})", a.rows(), a.cols(), b.rows(), b.cols());
        // The hit flash: the same figure again with a material in use, in the flash's colour.
        let white = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams::default()).expect("a material");
        let (stats, flashed) = frame(&|| {
            models.draw(&live, feet, 1.0, WHITE);
            gl_use_material(&white);
            models.draw(&live, feet, 1.0, Color::new(1.0, 0.1, 0.9, 1.0));
            gl_use_default_material();
        });
        assert_eq!(stats.figures, 1, "the flash is no figure of its own: {stats:?}");
        // (Every covered pixel of the figure is the flash's colour: the middle of each row.)
        let f = Cover::of(&flashed);
        let (top, bottom) = b.rows();
        let mut seen = 0;
        for y in (top + 2..bottom.saturating_sub(2)).step_by(3) {
            let row: Vec<usize> = b.pixels().filter(|p| p.1 == y).map(|p| p.0).collect();
            let Some(&x) = row.get(row.len() / 2) else { continue };
            let p = f.at(x, y);
            // (The picture is premultiplied: an edge pixel of the smoothing is the colour at less alpha.)
            let a = p[3].max(1);
            assert!(p[3] > 128 && p[0] * 255 / a > 220 && p[1] * 255 / a < 60 && p[2] * 255 / a > 200, "the hit flash isn't in its colour over the figure: {p:?} at ({x}, {y})");
            seen += 1;
        }
        assert!(seen > 3, "too few rows: {seen}");
        // Sitting: only the top half of the frame drawn, nothing below it.
        let (_, sitting) = frame(&|| {
            let r = picture_frame(&live, feet);
            models.draw_part(&live, Rect::new(0.0, 0.0, 1.0, 0.5), Rect::new(r.x, r.y, r.w, r.h * 0.5), WHITE);
        });
        let s = Cover::of(&sitting);
        let (stop, sbottom) = s.rows();
        assert!(s.on.iter().any(|x| *x) && stop <= top + 2 && sbottom + 4 < bottom, "the sitting figure isn't cut off below: rows {stop}..{sbottom} of {top}..{bottom}");
        // Lying: wider than high.
        let (_, lying) = frame(&|| models.draw_rotated(&live, feet, std::f32::consts::FRAC_PI_2, 1.0, WHITE));
        let l = Cover::of(&lying);
        let ((left, right), (ltop, lbottom)) = (l.cols(), l.rows());
        assert!(l.on.iter().any(|x| *x) && right - left > lbottom - ltop, "the lying figure stands: columns {left}..{right}, rows {ltop}..{lbottom}");
    });
}

/// New live poses are spread over frames: past the frame's few, a figure stands in its nearest
/// moment already made, and the new moment comes in the next frame.
#[test]
fn new_live_poses_wait_for_the_next_frame() {
    on_gpu(|_| {
        use crate::defs::{Appearance, Database};
        use crate::entity::Facing;
        let db = Database::default();
        let models = model::Models::load(&db, &|_| Err(std::io::Error::other("none")));
        let look = Appearance { model: crate::model::MANNEQUIN.into(), ..Default::default() };
        let gear = Default::default();
        let at = |time: f32| model::PoseReq { look: &look, gear: &gear, anim: "walk", time, once: false, facing: Facing::Right, turn: 0, bust: false };
        let times: Vec<f32> = (0..60).map(|i| i as f32 * 0.05).collect();
        // A frame: every moment of the walk asked for; how many poses are kept after it.
        let frame = || {
            models.begin_frame();
            let mut kept = 0;
            for &t in &times {
                let (cell, n, made, budget) = models.pose_live_budgeted(&db, &at(t));
                assert!(cell.is_some_and(|c| c.live.is_some()), "no live pose at {t}");
                assert!(made <= budget, "{made} poses made in one frame, the budget is {budget}");
                kept = n;
            }
            kept
        };
        let (first, second) = (frame(), frame());
        let (_, _, _, budget) = models.pose_live_budgeted(&db, &at(0.0));
        assert_eq!(first, budget as usize, "the first frame made more or fewer than its budget");
        assert!(second > first, "the waiting moments aren't made in the next frame: {second} kept, {first} before");
    });
}

/// Where `Models::draw` puts a pose's standard frame at `feet` (scale 1).
fn picture_frame(cell: &model::Cell, feet: Vec2) -> Rect {
    let at = feet - cell.feet / cell.px;
    Rect::new(at.x + cell.base.x / cell.px, at.y + cell.base.y / cell.px, cell.base.w / cell.px, cell.base.h / cell.px)
}

/// A lit pane is marked where it shows, not where a wall stands in front of it.
#[test]
fn a_pane_is_marked_only_where_it_shows() {
    on_gpu(|v| {
        let lit = colour([255, 200, 120, 255]);
        begin(v, &[]);
        // A pane in the open, and one with a wall in front of its left half.
        let pane_at = |x: f32, y: f32| [vec3(x - 8.0, 10.0, y), vec3(x + 8.0, 10.0, y), vec3(x - 8.0, 30.0, y)];
        set_anchor(vec2(144.0, 160.0));
        pane(pane_at(144.0, 161.5), &lit, Rect::new(0.0, 0.0, 1.0, 1.0), 1.0);
        // (The screen's x follows x - y: the wall covers 12..30 of it, the pane 12..36.)
        set_anchor(vec2(223.0, 206.0));
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(218.0, 198.0, 10.0, 8.0), 48.0, Color::new(0.5, 0.5, 0.5, 1.0));
        pane(pane_at(220.0, 190.0), &lit, Rect::new(0.0, 0.0, 1.0, 1.0), 1.0);
        let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(22.0)).expect("the scene's pass");
        assert_eq!(stats.panes, 2);
        let marks = last_marks().expect("the panes' marks");
        let mid = |x: f32, y: f32, dx: f32| v.to_screen(vec2(x + dx, y)) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale());
        let seen = pixel(&marks, &v, mid(144.0, 161.5, 0.0));
        assert!(seen[3] > 200, "the pane in the open isn't marked: {seen:?}");
        let (hidden, shown) = (pixel(&marks, &v, mid(220.0, 190.0, -5.0)), pixel(&marks, &v, mid(220.0, 190.0, 6.0)));
        assert!(hidden[3] < 20 && shown[3] > 200, "the wall in front doesn't hide the pane's left half: {hidden:?} {shown:?}");
    });
}

/// The scene's camera is the isometric view: a point on the ground lands where the ground
/// camera shows it, a point `h` above it `h * HEIGHT` upright pixels higher (as the poses,
/// rendered 30° from above, show heights), and nearer the viewer is nearer in depth.
#[test]
fn the_camera_puts_a_mesh_where_its_picture_was() {
    let v = iso::View { target: vec2(640.0, 480.0), scale: 1.5, screen: vec2(1280.0, 720.0) };
    let m = view_matrix(&v);
    let to_screen = |p: Vec3| {
        let c = m * p.extend(1.0);
        (vec2((c.x + 1.0) * 0.5 * v.screen.x, (1.0 - c.y) * 0.5 * v.screen.y), c.z)
    };
    for (x, y, h) in [(640.0, 480.0, 0.0), (700.0, 400.0, 0.0), (100.0, 900.0, 0.0), (700.0, 400.0, 64.0), (333.0, 777.0, 13.5)] {
        let (s, z) = to_screen(vec3(x, h, y));
        let want = v.to_screen(vec2(x, y)) - vec2(0.0, h * iso::HEIGHT * v.upright_scale());
        assert!(s.distance(want) < 1e-2, "({x}, {y}, {h}): {s} != {want}");
        assert!((0.0..=1.0).contains(&z), "depth {z}");
    }
    // South-east of a point is nearer the camera; higher is nearer too (seen from above).
    let (_, z0) = to_screen(vec3(640.0, 0.0, 480.0));
    let (_, z1) = to_screen(vec3(672.0, 0.0, 512.0));
    let (_, z2) = to_screen(vec3(640.0, 32.0, 480.0));
    assert!(z1 < z0 && z2 < z0, "{z0} {z1} {z2}");
}

/// A map's ground of two materials, red west of x = 160 and blue east of it, 8 x 8 tiles.
fn two_grounds() -> (crate::map::Map, super::super::Assets) {
    let mut map = crate::map::Map::new("two", 8, 8);
    map.materials = vec!["red".into(), "blue".into()];
    map.ground.fill(1);
    map.ground.paint_rect((160.0, 0.0), (255.0, 255.0), 2);
    let mut assets = super::super::Assets::empty(32.0);
    assets.materials.insert("red".into(), std::sync::Arc::new(Image::gen_image_color(64, 64, Color::from_rgba(200, 100, 50, 255))));
    assets.materials.insert("blue".into(), std::sync::Arc::new(Image::gen_image_color(64, 64, Color::from_rgba(50, 100, 200, 255))));
    (map, assets)
}

/// The ground lies in the scene with its materials where the flat drawing has them, and the
/// sun's shadow of what stands on it darkens it.
#[test]
fn the_ground_lies_in_the_scene_and_takes_the_shadows() {
    on_gpu(|v| {
        let (map, assets) = two_grounds();
        let mut renderer = super::super::ground::GroundRenderer::new();
        let ground = renderer.scene_ground(&map, &crate::defs::Database::default(), &assets, v.visible()).expect("the map's ground");
        assert!(!ground.chunks.is_empty());
        begin(v, &[]);
        set_anchor(vec2(100.0, 160.0));
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(88.0, 148.0, 24.0, 24.0), 96.0, Color::new(0.1, 0.9, 0.1, 1.0));
        super::ground(Some(ground));
        let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
        assert!(stats.chunks > 0);
        let pic = last_picture().expect("a picture");
        // Each material where it was painted (in the open).
        let (west, east) = (pixel(&pic, &v, v.to_screen(vec2(130.0, 200.0))), pixel(&pic, &v, v.to_screen(vec2(208.0, 176.0))));
        assert!(west[3] > 250 && (west[0] - 200).abs() < 12 && (west[2] - 50).abs() < 12, "not the red ground west: {west:?}");
        assert!(east[3] > 250 && (east[2] - 200).abs() < 12 && (east[0] - 50).abs() < 12, "not the blue ground east: {east:?}");
        // The red ground: lit at its colour, and somewhere in the block's shadow.
        let img = pic.get_texture_data();
        let reds: Vec<i32> = img.bytes.chunks(4).filter(|p| p[3] > 250 && p[0] as i32 > 2 * p[2] as i32 && p[0] > p[1]).map(|p| p[0] as i32).collect();
        let (lit, dark) = (reds.iter().copied().max().unwrap_or(0), reds.iter().copied().min().unwrap_or(0));
        assert!(lit > 190 && dark < 150, "no shadow on the ground (red {dark}..{lit})");
    });
}

/// What lies on the ground (drawn between [`flats_begin`] and [`flats_end`]) is under what
/// stands, hidden behind a wall; what is marked on it after the scene (a fight's tiles, the
/// editor's grid) is over everything standing, as the pictures before 0.39 had it.
#[test]
fn marks_go_over_what_stands_and_flats_under_it() {
    on_gpu(|v| {
        let (behind, open) = (vec2(144.0, 160.0), vec2(240.0, 150.0));
        let square = |at: Vec2, c: Color| {
            set_camera(&v.ground());
            draw_rectangle(at.x - 10.0, at.y - 10.0, 20.0, 20.0, c);
        };
        let (flat, mark) = (Color::new(0.1, 0.9, 0.1, 1.0), Color::new(0.1, 0.3, 1.0, 1.0));
        flats_begin();
        square(behind, flat);
        square(open, flat);
        flats_end();
        begin(v, &[]);
        set_anchor(vec2(144.0, 188.0));
        block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
        finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
        let screen = |s: Vec2| pixel(&gfx::screen_copy(), &v, s);
        let (b, o) = (screen(v.to_screen(behind)), screen(v.to_screen(open)));
        assert!(b[0] > b[1] + 40, "what lies behind the wall shows through it: {b:?}");
        assert!(o[1] > o[0] + 60 && o[1] > o[2] + 60, "what lies in the open isn't seen: {o:?}");
        square(behind, mark);
        let b = screen(v.to_screen(behind));
        assert!(b[2] > b[0] + 120, "the mark behind the wall is hidden by it: {b:?}");
    });
}

/// The shadow map is drawn when what casts changed, not again for the same frame; something
/// faded casts at its fade's strength. Skipped where the device draws no shadows.
#[test]
fn the_shadow_map_is_drawn_when_needed_and_faded_things_cast_faintly() {
    on_gpu(|v| {
        if !options().shadows {
            eprintln!("skipped: no shadows on this device");
            return;
        }
        let assets = super::super::Assets::empty(32.0);
        // A tall pillar at noon (its shadow on the ground plane: black at the shade's alpha).
        let frame = |x: f32, tint: Color| {
            begin(v, &[]);
            set_anchor(vec2(x + 12.0, 200.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(x, 176.0, 24.0, 24.0), 96.0, tint);
            let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
            let img = last_picture().expect("a picture").get_texture_data();
            let shade = img.bytes.chunks(4).filter(|p| p[0] < 6 && p[1] < 6 && p[2] < 6).map(|p| p[3] as i32).max().unwrap_or(0);
            (stats.shadow_drawn, shade)
        };
        let solid = Color::new(0.9, 0.9, 0.9, 1.0);
        let (first, dark) = frame(150.0, solid);
        let (again, same) = frame(150.0, solid);
        let (moved, _) = frame(170.0, solid);
        assert!(first && !again && moved, "drawn: first {first}, the same again {again}, moved {moved}");
        assert_eq!(dark, same, "the kept map shades as the drawn one");
        assert!(dark > 130, "no shadow of the pillar: {dark}");
        let (faded, faint) = frame(170.0, Color { a: 0.4, ..solid });
        assert!(faded && faint > dark / 5 && faint < dark * 3 / 4, "a pillar faded to 0.4 casts {faint} against {dark}");
    });
}

/// A thing that casts no shadow ([`casts_no_shadow`]: a prop whose `shadow` is off, a door in
/// its wall) leaves the ground lit, as a block, a card or a mesh; the next thing casts again.
#[test]
fn what_casts_no_shadow_leaves_the_ground_lit() {
    on_gpu(|v| {
        if !options().shadows {
            eprintln!("skipped: no shadows on this device");
            return;
        }
        let assets = super::super::Assets::empty(32.0);
        let white = Texture2D::from_rgba8(1, 1, &[255, 255, 255, 255]);
        // A tall pillar at noon, as a block or as an upright card; with a second pillar after it.
        let frame = |quiet: bool, card_: bool, second: bool| {
            begin(v, &[]);
            set_anchor(vec2(162.0, 200.0));
            if quiet {
                casts_no_shadow();
            }
            if card_ {
                set_camera(&v.upright(vec2(162.0, 200.0)));
                card(&white, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(150.0, 104.0, 24.0, 96.0), false, Color::new(0.9, 0.9, 0.9, 1.0), true);
                set_default_camera();
            } else {
                block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(150.0, 176.0, 24.0, 24.0), 96.0, Color::new(0.9, 0.9, 0.9, 1.0));
            }
            if second {
                set_anchor(vec2(100.0, 210.0));
                block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(88.0, 186.0, 24.0, 24.0), 96.0, Color::new(0.9, 0.9, 0.9, 1.0));
            }
            finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
            let img = last_picture().expect("a picture").get_texture_data();
            img.bytes.chunks(4).filter(|p| p[0] < 6 && p[1] < 6 && p[2] < 6).map(|p| p[3] as i32).max().unwrap_or(0)
        };
        for card_ in [false, true] {
            let (cast, none) = (frame(false, card_, false), frame(true, card_, false));
            assert!(cast > 130 && none == 0, "card {card_}: a shadow {cast}, without {none}");
        }
        assert!(frame(true, false, true) > 130, "the thing after one that casts none casts its own");
    });
}

/// What glows (a texture's emissive texture: glTF's emissive) is added after the light: a
/// block in a pillar's shadow goes dark, the same block glowing keeps its colour there.
#[test]
fn what_glows_keeps_its_colour_in_the_shade() {
    on_gpu(|v| {
        if !options().shadows {
            eprintln!("skipped: no shadows on this device");
            return;
        }
        let assets = super::super::Assets::empty(32.0);
        let sky = Sky::outdoor(15.0);
        let (dir, ..) = sun(sky);
        let pillar = Rect::new(120.0, 150.0, 24.0, 24.0);
        // A low block where the shadow of the pillar's point 40 high falls (beside it as seen).
        let shade = pillar.center() - vec2(dir.x, dir.z) / dir.y * 40.0;
        let small = Rect::new(shade.x - 8.0, shade.y - 8.0, 16.0, 16.0);
        let plain = colour([200, 60, 40, 255]);
        let glowing = colour([200, 60, 40, 255]);
        glowing.set_emissive(colour([200, 60, 40, 255]));
        let top = v.to_screen(small.center()) - vec2(0.0, 6.0 * iso::HEIGHT * v.upright_scale());
        let frame = |pillar_: bool, t: &Texture2D| {
            begin(v, &[]);
            if pillar_ {
                set_anchor(vec2(pillar.center().x, pillar.bottom()));
                block(None, Rect::new(0.0, 0.0, 1.0, 1.0), pillar, 120.0, Color::new(0.6, 0.6, 0.6, 1.0));
            }
            set_anchor(vec2(small.center().x, small.bottom()));
            block(Some(t), Rect::new(0.0, 0.0, 4.0, 4.0), small, 6.0, WHITE);
            finish(&assets, sky).expect("the scene's pass");
            pixel(&last_picture().expect("a picture"), &v, top)
        };
        let (lit, shaded, glow, glow_lit) = (frame(false, &plain), frame(true, &plain), frame(true, &glowing), frame(false, &glowing));
        assert!(lit[3] > 250 && lit[0] > lit[1] + 60, "the block isn't where it is looked for: {lit:?}");
        assert!(shaded[0] < lit[0] - 40, "the block isn't in the pillar's shadow: {lit:?} -> {shaded:?}");
        assert!(glow[0] >= lit[0] && glow[0] > glow[1] + 60 && glow[0] > glow[2] + 60, "the glowing block went dark in the shadow: {glow:?} (lit {lit:?}, shaded {shaded:?})");
        assert!(glow_lit[0] >= lit[0], "what glows is added to the light: {glow_lit:?} against {lit:?}");
    });
}

/// A `.glb` of a plain-coloured box of `size` (model units: across, up, front to back),
/// standing on the ground round its middle: a still model.
fn box_glb(size: Vec3) -> Vec<u8> {
    let half = vec3(size.x / 2.0, size.y / 2.0, size.z / 2.0);
    let (mut bin, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let n = Vec3::AXES[axis] * sign;
            let (u, w) = (Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]);
            let c = vec3(0.0, half.y, 0.0) + n * half[axis];
            let base = (bin.len() / 12) as u16;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = c + u * (a * half[(axis + 1) % 3]) + w * (b * half[(axis + 2) % 3]);
                bin.extend(p.to_array().iter().flat_map(|f| f.to_le_bytes()));
                normals.extend(n.to_array().iter().flat_map(|f| f.to_le_bytes()));
            }
            // (Counter-clockwise seen from outside.)
            let quad: [u16; 6] = if u.cross(w).dot(n) > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            indices.extend(quad.iter().flat_map(|i| (base + i).to_le_bytes()));
        }
    }
    let (np, nn, ni) = (bin.len(), normals.len(), indices.len());
    bin.extend(normals);
    bin.extend(indices);
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"material":0}}]}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0.8,0.4,0.2,1.0]}}}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{np}}},{{"buffer":0,"byteOffset":{np},"byteLength":{nn}}},{{"buffer":0,"byteOffset":{},"byteLength":{ni}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":24,"type":"VEC3","min":[{},0,{}],"max":[{},{},{}]}},{{"bufferView":1,"componentType":5126,"count":24,"type":"VEC3"}},{{"bufferView":2,"componentType":5123,"count":36,"type":"SCALAR"}}]}}"#,
        bin.len(),
        np + nn,
        -half.x,
        -half.z,
        half.x,
        size.y,
        half.z
    )
    .into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
    glb.extend((json.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bin);
    glb
}

/// A contact sheet's cells hold a still model as wide and deep as it is (a heap of treasure, a
/// campfire: much wider than tall, where a figure's frame is 1.1 times its height): none of it
/// is cut off at a cell's sides or bottom. A figure's cells stay twice its frame.
#[test]
fn a_wide_flat_model_keeps_its_sides_in_its_picture() {
    on_gpu(|_| {
        use crate::defs::{Appearance, Database, ModelDef};
        use crate::entity::Facing;
        let mut db = Database::default();
        db.models.push(ModelDef { height: 8.0, ..ModelDef::new("heap", "models/heap.glb") });
        db.reindex();
        let glb = box_glb(vec3(64.0, 8.0, 48.0));
        let models = model::Models::load(&db, &|_| Ok(glb.clone()));
        let sheet = |id: &str| {
            let look = Appearance { model: id.into(), ..Default::default() };
            let frame = models.frame_size(id).map(|(w, h)| ((w * model::PX) as u32, (h * model::PX) as u32)).expect("loaded");
            let (img, cell) = models.sheet(&db, &look, &Default::default(), &["idle".to_string()], &[Facing::Down], 1, Color::new(0.0, 0.0, 0.0, 0.0)).expect("the sheet");
            let (mut lo, mut hi) = ((u32::MAX, u32::MAX), (0, 0));
            for y in 0..img.height as u32 {
                for x in 0..img.width as u32 {
                    if img.get_pixel(x, y).a > 0.5 {
                        (lo, hi) = ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y)));
                    }
                }
            }
            (frame, cell, lo, hi)
        };
        let (frame, (cw, ch), lo, hi) = sheet("heap");
        // (Seen from above at an angle, the box is wider than its 64 units, at 2 pixels a unit.)
        assert!(hi.0 - lo.0 > 120, "the heap is drawn {} pixels wide: {lo:?} to {hi:?}", hi.0 - lo.0);
        assert!(lo.0 > 0 && hi.0 + 1 < cw && hi.1 + 1 < ch, "the heap is cut off by its {cw} x {ch} cell: {lo:?} to {hi:?} (frame {frame:?})");
        assert!(cw > frame.0 * 2, "the heap's cell grew past twice its frame {frame:?}: {cw} x {ch}");
        let (frame, cell, ..) = sheet(crate::model::MANNEQUIN);
        assert_eq!(cell, (frame.0 * 2, frame.1 * 2), "a figure's cells are twice its frame");
    });
}

/// A thin board (a tree's half-card) seen edge-on is not drawn as a line of its squeezed texels:
/// turned along the view it leaves (nearly) nothing, turned across it is drawn whole; a box
/// seen corner-on keeps every face.
#[test]
fn a_card_seen_edge_on_leaves_no_line() {
    on_gpu(|v| {
        use crate::defs::{Database, ModelDef};
        let mut db = Database::default();
        db.models.push(ModelDef { height: 40.0, ..ModelDef::new("board", "models/board.glb") });
        db.models.push(ModelDef { height: 40.0, ..ModelDef::new("box", "models/box.glb") });
        db.reindex();
        let mut assets = super::super::Assets::empty(32.0);
        // (A board 48 wide and next to nothing deep; a box.)
        assets.models = model::Models::load(&db, &|path| Ok(box_glb(if path.contains("board") { vec3(48.0, 40.0, 0.02) } else { vec3(24.0, 40.0, 24.0) })));
        prepare_models(&assets.models, assets.generation, &["board".to_string(), "box".to_string()]);
        let feet = vec2(176.0, 190.0);
        // How many pixels the model shows, turned `yaw` (an eighth of a turn either way and a little
        // more, as a placed copy's turn is never exact: one way the board runs nearly along the
        // view's own direction on the ground, the other across it).
        let drawn = |id: &str, yaw: f32| {
            begin(v, &[]);
            set_anchor(feet);
            prop(id, feet, yaw, false, WHITE);
            finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
            let img = last_picture().expect("a picture").get_texture_data();
            // (Its orange, not its shadow.)
            img.bytes.chunks(4).filter(|p| p[3] > 128 && i32::from(p[0]) > i32::from(p[2]) + 40).count()
        };
        let quarter = std::f32::consts::FRAC_PI_4 + 0.03;
        let (a, b, whole) = (drawn("board", quarter), drawn("board", -quarter), drawn("box", quarter));
        eprintln!("[edge_on] the board turned one way {a}, the other {b}; the box {whole}");
        let (along, across) = (a.min(b), a.max(b));
        assert!(across > 1000 && whole > 1000, "the board turned across and the box are drawn: {across}, {whole}");
        assert!(along * 50 < across, "the board along the view leaves a line: {along} pixels (across {across})");
    });
}

/// A building changed in the editor is drawn as it is now on a map that showed it before: the scene keeps no mesh and no
/// shape of the old one (the agent server's pictures showed it until the server was started again).
#[test]
fn a_building_built_again_is_drawn_anew() {
    on_gpu(|_| {
        use crate::defs::{BuildingShape, Database, PropDef};
        let house = |height: f32| PropDef { building: Some(BuildingShape { height, ..Default::default() }), hitbox: [96.0, 64.0], ..PropDef::fresh("house") };
        let (low, high) = (house(40.0), house(120.0));
        let mut db = Database::default();
        db.props.push(low.clone());
        db.reindex();
        let mut assets = super::super::Assets::empty(32.0);
        assets.rebuild_building(&low, &db);
        let id = crate::building::model_id("house");
        let tall = |a: &super::super::Assets| {
            prepare_models(&a.models, a.generation, std::slice::from_ref(&id));
            drawn_rect(&a.models, a.generation, &id, Vec2::ZERO, 0.0, false, Vec2::ZERO).expect("the house has a mesh").h
        };
        let was = tall(&assets);
        assert!(models_unprepared(assets.generation, std::slice::from_ref(&id)).is_empty());
        db.props[0] = high.clone();
        assets.rebuild_building(&high, &db);
        assert_eq!(models_unprepared(assets.generation, std::slice::from_ref(&id)), std::slice::from_ref(&id), "its mesh is to be made again");
        let now = tall(&assets);
        assert!(now > was + 30.0, "{was} -> {now}");
    });
}

/// A prop in the wind ([`prop_in_wind`]) sways with the frame's clock: its top moves to and fro,
/// its foot stays; a still prop, and one inside a building, don't move.
#[test]
fn a_prop_in_the_wind_sways_from_its_foot() {
    on_gpu(|v| {
        use crate::defs::{Database, ModelDef};
        let mut db = Database::default();
        db.models.push(ModelDef { height: 120.0, ..ModelDef::new("pole", "models/pole.glb") });
        db.reindex();
        let mut assets = super::super::Assets::empty(32.0);
        assets.models = model::Models::load(&db, &|_| Ok(box_glb(vec3(16.0, 120.0, 16.0))));
        prepare_models(&assets.models, assets.generation, &["pole".to_string()]);
        let feet = vec2(176.0, 200.0);
        // The middles (x, screen pixels) of the pole's top rows and of its foot's, `wind`
        // swaying, at clock time `t` (seconds), lit as `sky`.
        let drawn = |wind: f32, t: f32, sky: Sky| {
            gfx::time::set_fixed_step(Some(t - gfx::time::shader_time()));
            gfx::end_frame();
            gfx::begin_frame();
            begin(v, &[]);
            set_anchor(feet);
            prop_in_wind("pole", feet, 0.3, false, WHITE, wind);
            finish(&assets, sky).expect("the scene's pass");
            let img = last_picture().expect("a picture").get_texture_data();
            let w = img.width as usize;
            let rows: Vec<f32> = img
                .bytes
                .chunks(4 * w)
                .filter_map(|row| {
                    let xs: Vec<usize> = row.chunks(4).enumerate().filter(|(_, p)| p[3] > 128 && i32::from(p[0]) > i32::from(p[2]) + 40).map(|(x, _)| x).collect();
                    (!xs.is_empty()).then(|| xs.iter().sum::<usize>() as f32 / xs.len() as f32)
                })
                .collect();
            assert!(rows.len() > 40, "the pole is drawn: {} rows", rows.len());
            let mid = |r: &[f32]| r.iter().sum::<f32>() / r.len() as f32;
            (mid(&rows[..6]), mid(&rows[rows.len() - 6..]))
        };
        let spread = |wind: f32, sky: Sky| {
            let at: Vec<(f32, f32)> = [1.0, 1.6, 2.2, 2.8, 3.4].into_iter().map(|t| drawn(wind, t, sky)).collect();
            let range = |f: fn(&(f32, f32)) -> f32| at.iter().map(f).fold(f32::MIN, f32::max) - at.iter().map(f).fold(f32::MAX, f32::min);
            (range(|p| p.0), range(|p| p.1))
        };
        let (top, foot) = spread(8.0, Sky::outdoor(12.0));
        let (still_top, still_foot) = spread(0.0, Sky::outdoor(12.0));
        let (inside_top, _) = spread(8.0, Sky { indoors: true, ..Sky::outdoor(12.0) });
        gfx::time::set_fixed_step(None);
        eprintln!("[wind] the top moves {top:.2} px, the foot {foot:.2}; still {still_top:.2} / {still_foot:.2}; indoors {inside_top:.2}");
        assert!(top > 3.0, "the top sways: {top}");
        assert!(foot < 0.75, "the foot stays: {foot}");
        assert!(still_top < 0.01 && still_foot < 0.01 && inside_top < 0.01, "nothing else moves: {still_top} {still_foot} {inside_top}");
    });
}

/// A lamp lights the face of a wall turned to it more than the light map's circle alone
/// would, and the one turned aside less; without lamps the scene is as before.
#[test]
fn a_lamp_lights_the_face_turned_to_it() {
    on_gpu(|v| {
        let assets = super::super::Assets::empty(32.0);
        let pillar = Rect::new(160.0, 176.0, 32.0, 32.0);
        // The east face's middle and the south face's (a pillar 64 high).
        let up = |p: Vec2| v.to_screen(p) - vec2(0.0, 32.0 * iso::HEIGHT * v.upright_scale());
        let (east, south) = (up(vec2(pillar.right(), pillar.center().y)), up(vec2(pillar.center().x, pillar.bottom())));
        let frame = |lamp: bool| {
            if lamp {
                // (Half as strong: a full one's circle is its colour already, nothing brighter.)
                let spec = crate::defs::LightSpec { flicker: false, intensity: 0.5, ..crate::defs::LightSpec::torch(8.0) };
                let l = crate::light::Light { under: vec2(260.0, pillar.center().y), height: 32.0, ..crate::light::Light::new(pillar.center(), &spec) };
                lamps(Color::new(0.2, 0.2, 0.3, 1.0), &[l], 32.0, 0.0);
            }
            begin(v, &[]);
            set_anchor(vec2(pillar.center().x, pillar.bottom()));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), pillar, 64.0, Color::new(0.6, 0.6, 0.6, 1.0));
            let stats = finish(&assets, Sky::outdoor(23.0)).expect("the scene's pass");
            let pic = last_picture().expect("a picture");
            (stats.lamps, pixel(&pic, &v, east)[1], pixel(&pic, &v, south)[1])
        };
        let (none, e0, s0) = frame(false);
        let (one, e1, s1) = frame(true);
        assert_eq!((none, one), (0, 1));
        assert!(e1 > e0 + 10 && s1 < s0 - 10, "east (turned to the lamp) {e0} -> {e1}, south (aside) {s0} -> {s1}");
    });
}

/// A lamp past the shader's list still lights what stands near it as the ground there: on a map as dark as a mine (ambient
/// black) a pillar no listed lamp reaches keeps its colour in the scene (the light map darkens and lights it), and is not black.
#[test]
fn a_model_past_the_listed_lamps_keeps_the_light_maps_light() {
    on_gpu(|v| {
        let assets = super::super::Assets::empty(32.0);
        let pillar = Rect::new(240.0, 128.0, 32.0, 32.0);
        let south = v.to_screen(vec2(pillar.center().x, pillar.bottom())) - vec2(0.0, 32.0 * iso::HEIGHT * v.upright_scale());
        let frame = |lit: bool| {
            if lit {
                let spec = crate::defs::LightSpec { flicker: false, ..crate::defs::LightSpec::torch(1.0) };
                // As many lamps as the list holds round the view's middle, one more beside the pillar.
                let mut l: Vec<_> = (0..LAMPS).map(|k| crate::light::Light::new(v.target + vec2(k as f32, 0.0), &spec)).collect();
                assert!(v.target.distance(pillar.center()) > 80.0, "the listed lamps don't reach the pillar: {}", v.target);
                l.push(crate::light::Light::new(pillar.center(), &spec));
                lamps(Color::new(0.0, 0.0, 0.0, 1.0), &l, 32.0, 0.0);
            }
            begin(v, &[]);
            set_anchor(vec2(pillar.center().x, pillar.bottom()));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), pillar, 64.0, Color::new(0.6, 0.6, 0.6, 1.0));
            let stats = finish(&assets, Sky::outdoor(23.0)).expect("the scene's pass");
            (stats.lamps, pixel(&last_picture().expect("a picture"), &v, south))
        };
        let (_, plain) = frame(false);
        let (n, lit) = frame(true);
        assert_eq!(n, LAMPS);
        assert!(plain[1] > 40 && (0..3).all(|c| (plain[c] - lit[c]).abs() <= 1), "without lamps {plain:?}, past the list {lit:?}");
    });
}

/// The shader's lamps take as many rows as [`LAMPS`] gives them.
#[test]
fn the_shader_has_room_for_the_lamps() {
    assert!(SHADER.contains(&format!("lamps: array<vec4<f32>, {}>", 3 * LAMPS)));
    assert!(SHADER.contains(&format!("patches: array<vec4<f32>, {}>", 3 * PATCHES)));
    assert!(SHADER.contains(&format!("casters: array<vec4<f32>, {}>", 6 * super::super::interior::CASTERS)));
    let g = Globals::zero();
    assert!(g.bytes().len() <= 2048, "gfx::scene binds 2048 bytes of globals: {}", g.bytes().len());
}
