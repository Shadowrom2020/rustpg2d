//! Pictures of poses: busts, sketches' stills, contact sheets, and drawing a pose.

use super::*;

impl Models {
    /// The head and shoulders of a look as an image ([`BUST`] pixels square, rendered now
    /// whatever the frame's budget; read back from the GPU, so call it once, e.g. when exporting).
    pub fn bust_image(&self, db: &Database, look: &Appearance) -> Option<Image> {
        let look = self.look_of(look);
        let req = PoseReq { look: &look, gear: &Gear::default(), anim: "idle", time: 0.0, once: true, facing: Facing::Down, turn: 0, bust: true };
        let cell = self.pose_with(db, &req, false, PX, false)?;
        // (Drawn with a plain 2D camera: rows come back top first.)
        Some(cell.picture?.get_texture_data())
    }

    /// A pose rendered whole at a size of its own, outside the atlas, as the pictures a sketch is
    /// made from ([`Still`]): `req`'s pose turned a further `yaw(size)` degrees (`size`: what
    /// the pose covers across, up and from front to back, in its own units; positive turns its
    /// front from the viewer toward the right), seen `elevation` degrees from above, scaled to fit
    /// `fit` image pixels (`pad` pixels of clear room on every side included) by what it draws,
    /// what it holds and wears counted, at most `max_scale` image pixels per world pixel (the
    /// game draws it at one, times its look's size); when that keeps it smaller than fitted, it is
    /// drawn at `least + (1 - least) * allowed / fitted` of the fitted size instead, so every pose
    /// fills at least `least` of the room and a smaller one still looks smaller. Rendered now and read back from the GPU: make it
    /// once and keep what is made from it.
    #[allow(clippy::too_many_arguments)]
    pub fn still(&self, db: &Database, req: &PoseReq, yaw: &dyn Fn(Vec3) -> f32, elevation: f32, fit: Vec2, max_scale: f32, least: f32, pad: u32) -> Option<Still> {
        let look = self.look_of(req.look);
        let req = &PoseReq { look: &look, ..*req };
        let l = self.get(&req.look.model)?;
        let (clip_name, _, time) = clip_frame(l, req);
        let part_ids = parts_of(db, &req.look.model, req.look, req.gear);
        let parts: Vec<&Loaded> = part_ids.iter().filter_map(|id| self.get(id)).collect();
        let carried = crate::hands::carried_model(db, &req.gear.carrying).and_then(|id| self.get(&id));
        let mut p = posed(l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time, true);
        let own = p.turn.inverse();
        let (lo0, hi0) = p.points().map(|q| own.transform_point3(q)).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
        p.turn_by(yaw((hi0 - lo0).max(Vec3::ZERO)).to_radians());
        let (right, down, back) = view_axes(elevation.to_radians());
        // Its drawn bounds on the screen and its depth, in model units.
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for q in p.points() {
            let s = vec3(q.dot(right), q.dot(down), q.dot(back));
            (lo, hi) = (lo.min(s), hi.max(s));
        }
        if lo.x > hi.x {
            return None;
        }
        let size = (hi - lo).truncate().max(Vec2::splat(1e-4));
        let room = fit - Vec2::splat(2.0 * pad as f32 + 1.0);
        // Image pixels per model unit: fitted, and no more than `max_scale` per world pixel, unless
        // that is less than `least` of fitted (then between the two: a rat fills more of the
        // frame, a bat a little less).
        let fitted = (room.x / size.x).min(room.y / size.y);
        let most = max_scale * l.ppu / PX;
        let least = least.clamp(0.0, 1.0);
        let k = if most < fitted { fitted * (least + (1.0 - least) * most / fitted) } else { fitted }.max(1e-3);
        let (w, h) = ((size.x * k).ceil() as u32 + 2 * pad, (size.y * k).ceil() as u32 + 2 * pad);
        // The camera looks at the middle of the bounds, from just in front of the nearest point.
        let mid = (lo + hi) / 2.0;
        let target = right * mid.x + down * mid.y + back * hi.z;
        let depth = (hi.z - lo.z).max(1e-3);
        let camera = Camera3D {
            position: target + back * 1.0,
            target,
            up: Vec3::Y,
            fovy: h as f32 / k,
            aspect: Some(w as f32 / h as f32),
            projection: Projection::Orthographics,
            z_near: 0.5,
            z_far: 1.5 + depth,
        };
        let feet = vec2((0.0 - mid.x) * k + w as f32 / 2.0, (0.0 - mid.y) * k + h as f32 / 2.0);
        // (Through the scene's pass, as the game draws the pose.)
        let [albedo, normal, depth_px] = super::super::scene3d::live_stills(self, &p.parts, l.def.height.max(4.0) / l.height, camera.matrix(), w, h)?;
        Some(Still { albedo, normal, depth: depth_px, feet, scale: k * PX / l.ppu, z_px: k * (1.0 + depth) })
    }

    /// A contact sheet of `look` as the game draws it: a row per animation, `moments` moments of
    /// it per facing, on `ground` (image pixels, [`PX`] per world pixel; cells of `cell` pixels
    /// with the feet at the same place in each: the middle, three quarters down). Rendered now, whatever the frame's budget.
    /// A figure's cells are twice its frame; a still model's (a prop, a building: [`sheet_cell`])
    /// are at least as large as it draws, so a wide, flat one keeps its sides.
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(&self, db: &Database, look: &Appearance, gear: &Gear, anims: &[String], facings: &[Facing], moments: usize, ground: Color) -> Option<(Image, (u32, u32))> {
        let times: Vec<f32> = (0..moments.max(1)).map(|m| (m as f32 + 0.5) / moments.max(1) as f32).collect();
        self.sheet_at(db, look, gear, anims, facings, &times, ground, PX)
    }

    /// [`Models::sheet`] at chosen moments of each clip (`times`, 0..1) and `px` image pixels per world
    /// pixel (close views: the kit's contact sheets, `examples/figure_sheet.rs`).
    #[allow(clippy::too_many_arguments)]
    pub fn sheet_at(&self, db: &Database, look: &Appearance, gear: &Gear, anims: &[String], facings: &[Facing], times: &[f32], ground: Color, px: f32) -> Option<(Image, (u32, u32))> {
        let moments = times.len().max(1);
        let look = self.look_of(look);
        let l = self.get(&look.model)?;
        let k = px / PX;
        let (fw, fh) = (((l.frame.0 as f32 * k).round() as u32 + 1) & !1, ((l.frame.1 as f32 * k).round() as u32 + 1) & !1);
        let still = l.model.clips.is_empty() && l.model.joints.len() <= 1;
        // Room for swings and for what the figure holds.
        // (Room below the feet too: a building's front corner reaches past them.)
        let (cols, rows) = ((facings.len() * moments).max(1) as u32, anims.len().max(1) as u32);
        let fits = |(cw, ch): (u32, u32)| cols * cw <= 8192 && rows * ch <= 8192;
        if !fits((fw * 2, fh * 2)) {
            return None;
        }
        let mut drawn = Vec::new();
        for (r, anim) in anims.iter().enumerate() {
            for (fi, facing) in facings.iter().enumerate() {
                for m in 0..moments {
                    let time = times.get(m).copied().unwrap_or(0.5);
                    let req = PoseReq { look: &look, gear, anim, time, once: true, facing: *facing, turn: 0, bust: false };
                    let Some(cell) = self.pose_with(db, &req, false, px, false) else { continue };
                    let Some(all) = cell.picture.as_ref().map(|t| t.get_texture_data()) else { continue };
                    drawn.push(((fi * moments + m) as u32, r as u32, cell, all));
                }
            }
        }
        let (cw, ch) = if still { drawn.iter().fold((fw * 2, fh * 2), |size, (_, _, cell, _)| sheet_cell(size, cell)) } else { (fw * 2, fh * 2) };
        if !fits((cw, ch)) {
            return None;
        }
        let mut out = Image::gen_image_color((cols * cw) as u16, (rows * ch) as u16, ground);
        for (col, r, cell, all) in &drawn {
            let feet = ivec2((col * cw + cw / 2) as i32, (r * ch + ch * 3 / 4) as i32);
            let top_left = feet - ivec2(cell.feet.x as i32, cell.feet.y as i32);
            for y in 0..cell.rect.h as i32 {
                for x in 0..cell.rect.w as i32 {
                    let (ox, oy) = (top_left.x + x, top_left.y + y);
                    let mut px = all.get_pixel(x as u32, y as u32);
                    let inside = ox >= 0 && oy >= 0 && (ox as u32) < cols * cw && (oy as u32) < rows * ch;
                    // (Premultiplied: laid over the ground by how much of the pixel it covers, or a shaft thinner than a pixel is cut to
                    // pieces where it goes over from one column of pixels to the next. Without a ground each is all or nothing.)
                    if ground.a >= 1.0 && px.a > 0.0 && inside {
                        let (under, left) = (out.get_pixel(ox as u32, oy as u32), 1.0 - px.a);
                        px = Color::new(px.r + under.r * left, px.g + under.g * left, px.b + under.b * left, 1.0);
                    }
                    if px.a > 0.5 && inside {
                        out.set_pixel(ox as u32, oy as u32, px);
                    }
                }
            }
        }
        Some((out, (cw, ch)))
    }

    /// A pose's picture of its own as the scene draws a live pose (the editor's thumbnails and
    /// workshops, [`Self::sheet`], [`Self::bust_image`]), laid out as [`shot`] lays it out.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn picture_of(&self, l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32, px: f32) -> Cell {
        let p = posed(l, parts, carried, &|f: &str| self.item(f), db, req, clip, time, true);
        let s = shot(l, req, px, &p);
        let crop = s.crop;
        let whole = Rect::new(0.0, 0.0, crop.w, crop.h);
        let mut cell = cell_of(l, &p, &s);
        let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
        let near = !req.bust && l.lowest < l.height * 0.1;
        let live = Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, yaw: p.yaw, clip: String::new(), moment: 0.0, stand: l.height, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop };
        let (w, h) = (crop.w as u32, crop.h as u32);
        let picture = super::super::scene3d::live_picture(self, &live, whole, w, h);
        // (Copied into a target of its own: the scene's picture is drawn into again.)
        let rt = render_target_ex(w.max(1), h.max(1), RenderTargetParams { sample_count: 1 });
        let m = premul_material(&mut self.cache.borrow_mut());
        push_camera_state();
        set_camera(&page_camera(&rt));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        if let Some(picture) = picture {
            gl_use_material(&m);
            draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(crop.w, crop.h)), ..Default::default() });
            gl_use_default_material();
        }
        pop_camera_state();
        cell.picture = Some(rt.texture.clone());
        cell
    }

    /// While the scene is collected ([`super::super::scene3d::capturing`]), a pose's picture is an upright
    /// card there instead of a picture drawn now (`src` of it into `dest`, in the coordinates drawn
    /// in now). Not while another material is in use (the hit flash).
    fn as_card(&self, cell: &Cell, dest: Rect, src: Rect, flip: bool, tint: Color) -> bool {
        if !super::super::scene3d::capturing() || gl_current_material().is_some() {
            return false;
        }
        let Some(texture) = &cell.picture else { return false };
        super::super::scene3d::card(texture, src, dest, flip, premul(tint), false);
        true
    }

    /// The material poses are drawn with (premultiplied alpha): the 3D scene keeps what is drawn
    /// with it (a figure lying in a bed: `render::scene3d::begin`).
    pub fn premultiplied_material(&self) -> Material {
        premul_material(&mut self.cache.borrow_mut())
    }

    /// Draws a pose's picture through `f` (its texture), with premultiplied alpha (it holds
    /// premultiplied colours: `tint` is made so), unless another material is in use (the hit
    /// flash's white silhouette, which reads only the alpha: `tint` goes as it is).
    fn drawing(&self, cell: &Cell, tint: Color, f: impl FnOnce(&Texture2D, Color)) {
        let Some(texture) = &cell.picture else { return };
        if gl_current_material().is_some() {
            return f(texture, tint);
        }
        let m = premul_material(&mut self.cache.borrow_mut());
        gl_use_material(&m);
        f(texture, premul(tint));
        gl_use_default_material();
    }

    /// A live pose ([`Cell::live`]) drawn: into the scene while it is collected (`feet` in the
    /// coordinates drawn in now, `size` times its size, `lay` how it stands or lies; with another
    /// material in use, as the hit flash in `tint`), else as a picture over `dest` (`part` of the
    /// cell, in its pixels; no flash there).
    #[allow(clippy::too_many_arguments)]
    fn draw_live(&self, cell: &Cell, live: &std::rc::Rc<Live>, feet: Vec2, size: f32, flip: bool, tint: Color, lay: super::super::scene3d::Lay, dest: Rect, part: Rect) {
        if super::super::scene3d::capturing() {
            super::super::scene3d::figure(cell, live, feet, size, flip, tint, gl_current_material().is_some(), lay);
        } else if gl_current_material().is_none() {
            super::super::scene3d::figure_picture(self, live, cell.next.as_ref(), dest, part, tint);
        }
    }

    /// Draws a rendered pose with its feet at `feet` (world pixels), `size` times its size.
    pub fn draw(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color) {
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = feet - cell.feet / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(cell, live, feet, size, false, tint, super::super::scene3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.as_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, false, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), ..Default::default() }));
    }

    /// [`Models::draw`], mirrored left to right when `flip` (decorations placed mirrored).
    pub fn draw_flipped(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color, flip: bool) {
        if !flip {
            return self.draw(cell, feet, size, tint);
        }
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = vec2(feet.x - (cell.rect.w - cell.feet.x) / cell.px * size, feet.y - cell.feet.y / cell.px * size);
        if let Some(live) = &cell.live {
            return self.draw_live(cell, live, feet, size, true, tint, super::super::scene3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.as_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, true, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), flip_x: true, ..Default::default() }));
    }

    /// Where [`Models::draw_flipped`] puts what the pose covers ([`Cell::drawn`]: not the cell's
    /// empty margin), in the coordinates it draws in.
    pub fn drawn_rect(&self, cell: &Cell, feet: Vec2, size: f32, flip: bool) -> Rect {
        let k = size / cell.px;
        let d = cell.drawn;
        let (left, x) = if flip { (feet.x - (cell.rect.w - cell.feet.x) * k, cell.rect.w - d.x - d.w) } else { (feet.x - cell.feet.x * k, d.x) };
        Rect::new(left + x * k, feet.y - cell.feet.y * k + d.y * k, d.w * k, d.h * k)
    }

    /// Draws a rendered pose into `dest` (screen pixels; UI portraits, windows).
    pub fn draw_in(&self, cell: &Cell, dest: Rect, tint: Color) {
        let (kx, ky) = (dest.w / cell.base.w, dest.h / cell.base.h);
        let at = vec2(dest.x - cell.base.x * kx, dest.y - cell.base.y * ky);
        if let Some(live) = &cell.live {
            if gl_current_material().is_none() {
                super::super::scene3d::figure_picture(self, live, cell.next.as_ref(), Rect::new(at.x, at.y, cell.rect.w * kx, cell.rect.h * ky), cell.rect, tint);
            }
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, at.x, at.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(vec2(cell.rect.w * kx, cell.rect.h * ky)), ..Default::default() }));
    }

    /// Draws part `part` (fractions of the frame: x, y, w, h) of a rendered pose into `dest`.
    pub fn draw_part(&self, cell: &Cell, part: Rect, dest: Rect, tint: Color) {
        let r = Rect::new(cell.rect.x + cell.base.x, cell.rect.y + cell.base.y, cell.base.w, cell.base.h);
        let src = Rect::new(r.x + part.x * r.w, r.y + part.y * r.h, part.w * r.w, part.h * r.h);
        // (Only what lies in the cell: around it the frame is clear.)
        let Some(inside) = src.intersect(cell.rect) else { return };
        let (kx, ky) = (dest.w / src.w.max(1e-6), dest.h / src.h.max(1e-6));
        let to = Rect::new(dest.x + (inside.x - src.x) * kx, dest.y + (inside.y - src.y) * ky, inside.w * kx, inside.h * ky);
        if let Some(live) = &cell.live {
            // (In the scene: the whole figure where the part puts it, cut off below the part.)
            let feet = vec2(dest.x + (cell.feet.x - src.x) * kx, dest.y + (cell.feet.y - src.y) * ky);
            return self.draw_live(cell, live, feet, kx * cell.px, false, tint, super::super::scene3d::Lay::Cut(to.bottom()), to, inside);
        }
        if self.as_card(cell, to, inside, false, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, to.x, to.y, tint, DrawTextureParams { source: Some(inside), dest_size: Some(to.size()), ..Default::default() }));
    }

    /// Draws a rendered pose turned by `angle` (radians) about `center` (world pixels), as big
    /// as it is drawn standing (a character lying in a bed).
    pub fn draw_rotated(&self, cell: &Cell, center: Vec2, angle: f32, size: f32, tint: Color) {
        // The standard frame's middle at `center`, turned about it.
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let mid = vec2(cell.base.x + cell.base.w / 2.0, cell.base.y + cell.base.h / 2.0) / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(cell, live, center, size, false, tint, super::super::scene3d::Lay::Lie { center, angle }, Rect::new(center.x - mid.x, center.y - mid.y, dest.x, dest.y), cell.rect);
        }
        let params = DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), rotation: angle, pivot: Some(center), ..Default::default() };
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, center.x - mid.x, center.y - mid.y, tint, params));
    }

    /// The picture of a pose ([`Models::picture`]: None for a live one), the pose's place in it
    /// (texture coordinates 0..1: all of it) and the standard frame's place in the pose (fractions
    /// of it): the editor shows it in egui without copying.
    pub fn cell_texture(&self, cell: &Cell) -> Option<(Texture2D, Rect, Rect)> {
        let r = cell.rect;
        let b = cell.base;
        Some((cell.picture.clone()?, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(b.x / r.w, b.y / r.h, b.w / r.w, b.h / r.h)))
    }
}

/// A contact sheet's cell (`size`, even pixels) grown to hold what `cell` draws with its feet where
/// [`Models::sheet`] puts them: the middle, three quarters down. The frame of [`layout`] is a
/// figure's, 1.1 times its height wide: a prop much wider or deeper than it is tall (a campfire, a
/// heap of treasure, an oven) reaches past twice that.
fn sheet_cell(size: (u32, u32), cell: &Cell) -> (u32, u32) {
    let (d, f) = (cell.drawn, cell.feet);
    let half = (f.x - d.x).max(d.x + d.w - f.x).max(0.0);
    let (up, down) = ((f.y - d.y).max(0.0), (d.y + d.h - f.y).max(0.0));
    let even = |v: f32| (v.ceil() as u32 + 3) & !1;
    (size.0.max(even(2.0 * half)), size.1.max(even((up * 4.0 / 3.0).max(down * 4.0))))
}

/// A pose rendered for a still picture ([`Models::still`]): its colours without light (alpha:
/// what it covers), its normals (`rgb` = normal * 0.5 + 0.5, turned as seen) and its depth (`r`
/// coarse, `g` fine: 0 nearest), all of the same size, top row first.
pub struct Still {
    pub albedo: Image,
    pub normal: Image,
    pub depth: Image,
    /// Where its feet are in the pictures (pixels from the top left).
    pub feet: Vec2,
    /// Picture pixels per world pixel.
    pub scale: f32,
    /// Picture pixels of distance per unit of the depth picture's value.
    pub z_px: f32,
}

/// Premultiplied alpha: colours already multiplied by their alpha are laid over what is there
/// (the pictures of poses and how they are drawn; a tint drawn with it is premultiplied too, [`premul`]).
const PREMULTIPLIED: BlendState = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));

/// The plain drawing shader with premultiplied blending.
pub(super) fn premul_material(c: &mut Cache) -> Material {
    if c.premul.is_none() {
        let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
        let m = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).expect("premultiplied shader");
        c.premul = Some(m);
    }
    c.premul.clone().unwrap()
}

/// A tint as pictures of poses are drawn with it: its colour multiplied by its alpha.
pub fn premul(tint: Color) -> Color {
    Color::new(tint.r * tint.a, tint.g * tint.a, tint.b * tint.a, tint.a)
}

/// A camera drawing into a picture in its texture's own pixels (y down as sampled).
pub(super) fn page_camera(rt: &RenderTarget) -> Camera2D {
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, rt.texture.width(), rt.texture.height()));
    cam.zoom.y = -cam.zoom.y;
    cam.render_target = Some(rt.clone());
    cam
}
