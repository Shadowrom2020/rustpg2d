//! The isometric view: the square world (tiles of 32 px, unchanged in maps, collision and rules)
//! shown as 2:1 diamonds, seen from the south-east and 30° above.
//!
//! - A world point `p` lands at `project(p)` = (x − y, (x + y) / 2) screen pixels at zoom 1, so a
//!   tile is a 64 × 32 diamond. The ground camera ([`View::ground`]) is a `Camera2D` turned 45°
//!   and squashed to half height that does exactly this, so everything drawn flat in world
//!   coordinates (the painted ground, flat decorations, the fight grid, areas, the light map) and
//!   mouse picking (its inverse) need nothing else.
//! - Things that stand (characters, props, trees, overlays above heads) are drawn unturned
//!   through [`View::upright`]: a plain camera that puts their feet where the ground camera shows
//!   them, at [`UPRIGHT`] times their world size.
//! - Depth: what stands nearer the viewer (larger `x + y`) is drawn later; footprints larger than
//!   a point (buildings, counters, beds) are ordered by their boxes ([`order`]).

use gfx::prelude::*;

/// Screen pixels (at zoom 1) of one world pixel of something upright: a tile's edge is √2 long on
/// screen, and figures, props and pictures keep their size against it.
pub const UPRIGHT: f32 = std::f32::consts::SQRT_2;

/// How much of the world the normal view shows from top to bottom: projected world pixels (at
/// zoom 1 a tile's diamond is 32 of them high), so 15 tiles' diamonds.
pub const VIEW_HEIGHT: f32 = 480.0;
/// The window height (pixels) up to which the view only grows with the window: the art's own
/// detail (a tile 192 x 96 pixels). Above it the view shows more of the world instead.
pub const DETAIL_HEIGHT: f32 = 1440.0;
/// How much more of the world a window taller than [`DETAIL_HEIGHT`] shows at most, before the
/// view grows with the window again.
pub const MORE_WORLD: f32 = 1.5;

/// The view's scale (screen pixels per projected world pixel, [`View::scale`]) for a window of
/// `w` x `h` pixels, as the user decided (2026-12-01): the picture grows with the window (a tile
/// 96 x 48 pixels at 720 high, 144 x 72 at 1080) up to [`DETAIL_HEIGHT`]; taller windows show
/// more of the world at that scale, up to [`MORE_WORLD`] times as much, and only then does the
/// picture grow again. The height decides, so a wide window shows more at its sides; a window
/// narrower than 16:9 is measured by its width (it shows as much across as a 16:9 one).
pub fn normal_scale(w: f32, h: f32) -> f32 {
    let m = h.min(w * 9.0 / 16.0).max(1.0);
    if m <= DETAIL_HEIGHT {
        m / VIEW_HEIGHT
    } else if m <= DETAIL_HEIGHT * MORE_WORLD {
        DETAIL_HEIGHT / VIEW_HEIGHT
    } else {
        m / (VIEW_HEIGHT * MORE_WORLD)
    }
}

/// Screen offset (zoom 1) of world point `p`: (x − y, (x + y) / 2).
pub fn project(p: Vec2) -> Vec2 {
    vec2(p.x - p.y, (p.x + p.y) * 0.5)
}

/// The world point that [`project`] puts at screen offset `s`.
pub fn unproject(s: Vec2) -> Vec2 {
    vec2(s.x * 0.5 + s.y, -s.x * 0.5 + s.y)
}

/// A direction on the screen (the keys: x right, y down) as a direction in the world,
/// normalized (zero stays zero).
pub fn screen_dir_to_world(d: Vec2) -> Vec2 {
    unproject(d).normalize_or_zero()
}

/// The movement keys held (x: left -1 / right +1, y: up -1 / down +1) as a direction in the world,
/// normalized. One key walks straight along the screen (a diamond's corner to corner); two keys
/// (up and right…) walk along a tile row, as the diamond's edge runs on the screen (2:1, not 45°),
/// so the hero keeps to one row of tiles instead of drifting across them.
pub fn keys_to_world(keys: Vec2) -> Vec2 {
    let k = if keys.x != 0.0 && keys.y != 0.0 { vec2(keys.x, keys.y * 0.5) } else { keys };
    screen_dir_to_world(k)
}

/// A world direction as the screen shows it (normalized).
pub fn world_dir_to_screen(d: Vec2) -> Vec2 {
    project(d).normalize_or_zero()
}

/// A ground offset `d` (world pixels) as an offset in the upright drawing of something standing
/// there: what the screen shows, at the upright scale (a fishing line reaching out over the water).
pub fn lay(d: Vec2) -> Vec2 {
    project(d) / UPRIGHT
}

/// How near the viewer a world point is: drawn later the larger it is.
pub fn depth(p: Vec2) -> f32 {
    p.x + p.y
}

/// The view of one frame: where the camera looks (a world point) and its zoom (screen pixels per
/// projected pixel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub target: Vec2,
    pub scale: f32,
    /// The window's size in pixels.
    pub screen: Vec2,
}

impl View {
    pub fn new(target: Vec2, scale: f32) -> Self {
        Self { target, scale, screen: vec2(screen_width(), screen_height()) }
    }

    /// The same view in points `k` times smaller (the interface's scale changed from `s` to `s / k`:
    /// screen positions are counted in other points, the picture stays).
    pub fn rescaled(self, k: f32) -> View {
        if k == 1.0 {
            return self;
        }
        View { target: self.target, scale: self.scale * k, screen: self.screen * k }
    }

    /// The camera for everything lying on the ground.
    pub fn ground(&self) -> Camera2D {
        let k = 2.0 * self.scale * UPRIGHT;
        Camera2D { target: self.target, rotation: 45.0, zoom: vec2(k / self.screen.x, k * 0.5 / self.screen.y), ..Default::default() }
    }

    /// The screen position of world point `p` (what the ground camera shows there).
    pub fn to_screen(&self, p: Vec2) -> Vec2 {
        project(p - self.target) * self.scale + self.screen / 2.0
    }

    /// The world point (on the ground) under screen position `s`.
    pub fn to_world(&self, s: Vec2) -> Vec2 {
        unproject((s - self.screen / 2.0) / self.scale) + self.target
    }

    /// Screen pixels per world pixel of something upright.
    pub fn upright_scale(&self) -> f32 {
        self.scale * UPRIGHT
    }

    /// The camera for something standing at `feet`: unturned, at [`View::upright_scale`], with
    /// `feet` where the ground camera shows it. Drawing code keeps its world coordinates around
    /// the feet (a head `h` pixels above them is `feet − (0, h)`).
    pub fn upright(&self, feet: Vec2) -> Camera2D {
        let u = self.upright_scale();
        let target = feet - project(feet - self.target) * (self.scale / u);
        Camera2D { target, zoom: vec2(2.0 * u / self.screen.x, 2.0 * u / self.screen.y), ..Default::default() }
    }

    /// The screen position `lift` world pixels above `feet` (an overlay over a head).
    pub fn above(&self, feet: Vec2, lift: f32) -> Vec2 {
        self.to_screen(feet) - vec2(0.0, lift * self.upright_scale())
    }

    /// The bounding box (world) of the ground the screen shows.
    pub fn visible(&self) -> Rect {
        let s = self.screen;
        let ps = [self.to_world(vec2(0.0, 0.0)), self.to_world(vec2(s.x, 0.0)), self.to_world(vec2(0.0, s.y)), self.to_world(s)];
        let (mut lo, mut hi) = (ps[0], ps[0]);
        for p in ps {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }
}

/// How much higher on the screen (at zoom 1, in upright pixels) a point `h` world pixels above the
/// ground is: the figure renderer's camera looks from 30° above, so heights shrink by its cosine.
pub const HEIGHT: f32 = 0.866_025_4;

/// The height a block in front of the hero is cut down to (world pixels): a stub that shows
/// where the wall runs.
pub const STUB: f32 = 6.0;

/// The height a door in a near wall inside a building is drawn at (world pixels): its threshold,
/// so the low course of the wall shows a doorway where it is.
pub const DOORWAY: f32 = 1.0;

/// Draws a block: footprint `r` (world pixels) raised `height` world pixels, its visible faces
/// (south, east, top) through `v` in window pixels (the caller sets the default camera), each
/// showing `tex` (a texture and the source rect of the picture), shaded like the pre-rendered
/// props: light from the north-west, the east face darkest.
pub fn draw_block(v: &View, r: Rect, height: f32, tex: Option<(&Texture2D, Rect)>, tint: Color) {
    let lift = vec2(0.0, height * HEIGHT * v.upright_scale());
    let g = |x: f32, y: f32| v.to_screen(vec2(x, y));
    let (nw, ne, se, sw) = (g(r.x, r.y), g(r.right(), r.y), g(r.right(), r.bottom()), g(r.x, r.bottom()));
    let (tw, th) = tex.map_or((1.0, 1.0), |(t, _)| (t.width().max(1.0), t.height().max(1.0)));
    let src = tex.map_or(Rect::new(0.0, 0.0, 1.0, 1.0), |(_, s)| s);
    let shade = |k: f32| Color::new(tint.r * k, tint.g * k, tint.b * k, tint.a);
    let quad = |pts: [Vec2; 4], k: f32, src: Rect| {
        let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let c = shade(k);
        let vertices = pts
            .iter()
            .zip(uv)
            .map(|(p, (u, w))| gfx::models::Vertex::new(p.x, p.y, 0.0, (src.x + u * src.w) / tw, (src.y + w * src.h) / th, c))
            .collect();
        draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: tex.map(|(t, _)| t.clone()) });
    };
    if height > 0.0 {
        quad([sw - lift, se - lift, se, sw], 0.92, src);
        quad([se - lift, ne - lift, ne, se], 0.68, src);
        // The top: the picture's top band (a wall picture's beam or coping) stretched over it.
        quad([nw - lift, ne - lift, se - lift, sw - lift], 0.62, Rect::new(src.x, src.y, src.w, (src.h / 8.0).max(1.0)));
    } else {
        quad([nw, ne, se, sw], 1.0, src);
    }
}

/// The figure a cut-away keeps in view: its width and height in world pixels of something
/// upright, around and above its feet (as the see-through cover measures a body).
pub const FIGURE: Vec2 = vec2(0.6 * 32.0, 1.3 * 32.0);

/// Room kept clear around the figure (screen pixels at zoom 1, where a tile is a 64 × 32
/// diamond): beside it half a tile's width, below the feet the tile it walks to next, a little
/// above its head.
pub const KEEP_SIDE: f32 = 32.0;
pub const KEEP_BELOW: f32 = 24.0;
pub const KEEP_ABOVE: f32 = 8.0;

/// More room around the figure for a block that is cut already (screen pixels at zoom 1): it goes
/// back up only once the figure is clearly out from behind it, so walking along a wall doesn't
/// make its blocks flicker.
pub const HOLD: f32 = 16.0;

/// How many blocks on along a straight run of wall go down with a cut one ([`with_runs`]).
pub const RUN: usize = 1;

/// The outline on the screen (zoom 1, [`project`]ed world pixels) of a block on footprint `r`
/// (world pixels) raised `height` world pixels, as [`draw_block`] draws it: its diamond with the
/// top lifted, a hexagon clockwise on the screen (top, right, the right foot, bottom, the left
/// foot, left).
pub fn block_outline(r: Rect, height: f32) -> [Vec2; 6] {
    let up = vec2(0.0, height.max(0.0) * HEIGHT * UPRIGHT);
    let (t, rt, b, l) = (project(vec2(r.x, r.y)), project(vec2(r.right(), r.y)), project(vec2(r.right(), r.bottom())), project(vec2(r.x, r.bottom())));
    [t - up, rt - up, rt, b, l, l - up]
}

/// Whether convex polygon `poly` and rectangle `r` overlap (more than touching): no axis
/// separates them (the rectangle's two and the polygon's edges' normals).
fn overlaps(poly: &[Vec2], r: Rect) -> bool {
    let corners = [vec2(r.x, r.y), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())];
    let span = |pts: &[Vec2], a: Vec2| pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(a)), hi.max(p.dot(a))));
    let edges = (0..poly.len()).map(|k| (poly[(k + 1) % poly.len()] - poly[k]).perp()).filter(|a| a.length_squared() > 1e-6);
    [vec2(1.0, 0.0), vec2(0.0, 1.0)].into_iter().chain(edges).all(|a| {
        let ((p0, p1), (r0, r1)) = (span(poly, a), span(&corners, a));
        p0 < r1 && r0 < p1
    })
}

/// Whether a footprint `r` (world pixels) is drawn after a figure standing at `feet`, so it can
/// cover it: it is not wholly west or wholly north of the feet (as [`order`] decides).
pub fn in_front(r: Rect, feet: Vec2) -> bool {
    r.right() > feet.x && r.bottom() > feet.y
}

/// Whether a block on footprint `r` (world pixels) raised `height` hides a figure standing at
/// `feet`: it is drawn after the figure (not wholly west or north of the feet) and its drawn box
/// ([`block_outline`]) covers the figure ([`FIGURE`]) or the room kept around it ([`KEEP_SIDE`],
/// [`KEEP_BELOW`], [`KEEP_ABOVE`]). `held`: it was cut last frame, and the room is [`HOLD`]
/// larger. No fixed radius: a wall two tiles beside the figure is left standing.
pub fn hides(r: Rect, height: f32, feet: Vec2, held: bool) -> bool {
    if !in_front(r, feet) {
        return false;
    }
    let hold = if held { HOLD } else { 0.0 };
    let s = project(feet);
    let half = FIGURE.x * UPRIGHT / 2.0 + KEEP_SIDE + hold;
    let top = FIGURE.y * UPRIGHT + KEEP_ABOVE + hold;
    let keep = Rect::new(s.x - half, s.y - top, 2.0 * half, top + KEEP_BELOW + hold);
    overlaps(&block_outline(r, height), keep)
}

/// Whether a block on footprint `r` raised `height` is drawn over ground point `p` on the screen:
/// it is drawn after what stands there ([`in_front`]) and its drawn box ([`block_outline`]) holds
/// the point's place.
pub fn covers(r: Rect, height: f32, p: Vec2) -> bool {
    if !in_front(r, p) {
        return false;
    }
    let (poly, s) = (block_outline(r, height), project(p));
    // (The outline runs clockwise on the screen: the point lies on the inner side of every edge.)
    (0..poly.len()).all(|k| {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        (b - a).perp_dot(s - a) >= 0.0
    })
}

/// Whether blocks `a` and `b` (footprints) are neighbours in one straight run of wall: in the
/// same row (the same north and south edges) touching end to end, or in the same column.
fn in_a_run(a: Rect, b: Rect) -> bool {
    let near = |p: f32, q: f32| (p - q).abs() < 0.5;
    (near(a.y, b.y) && near(a.h, b.h) && (near(a.right(), b.x) || near(b.right(), a.x))) || (near(a.x, b.x) && near(a.w, b.w) && (near(a.bottom(), b.y) || near(b.bottom(), a.y)))
}

/// `cut` (one flag per block of `blocks`, their footprints) with the neighbours of each cut block
/// in its straight run cut too, up to `reach` blocks on: the cut ends a step beyond what covers
/// the figure, and a block left alone between two cut ones goes down with them (no teeth). Only
/// blocks that `may` go down are taken (those in front of the figure: a run never lowers the
/// wall behind or beside it, which can't cover it).
pub fn with_runs(blocks: &[Rect], cut: &[bool], may: &[bool], reach: usize) -> Vec<bool> {
    let mut out = cut.to_vec();
    if reach == 0 || !cut.iter().any(|c| *c) {
        return out;
    }
    let mut front: Vec<usize> = (0..blocks.len()).filter(|&k| cut[k]).collect();
    for _ in 0..reach {
        let mut next = Vec::new();
        for &k in &front {
            for (j, b) in blocks.iter().enumerate() {
                if !out[j] && may[j] && in_a_run(blocks[k], *b) {
                    out[j] = true;
                    next.push(j);
                }
            }
        }
        front = next;
    }
    out
}

/// A soft round shadow on the ground (through the ground camera, so it lies as an ellipse):
/// darkest `alpha` in the middle `c`, gone at `radius` world pixels.
pub fn blob_shadow(c: Vec2, radius: f32, alpha: f32) {
    const N: u16 = 20;
    let v = |p: Vec2, a: f32| gfx::models::Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.0, 0.0, a));
    let mut vertices = vec![v(c, alpha)];
    let mut indices = Vec::with_capacity(N as usize * 9);
    for k in 0..N {
        let t = k as f32 / N as f32 * std::f32::consts::TAU;
        let d = vec2(t.cos(), t.sin());
        vertices.push(v(c + d * radius * 0.55, alpha * 0.7));
        vertices.push(v(c + d * radius, 0.0));
    }
    for k in 0..N {
        let (i0, o0, i1, o1) = (1 + 2 * k, 2 + 2 * k, 1 + 2 * ((k + 1) % N), 2 + 2 * ((k + 1) % N));
        indices.extend_from_slice(&[0, i0, i1, i0, o0, o1, i0, o1, i1]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// A soft dark patch on the ground under something standing on rectangle `r` (world pixels,
/// through the ground camera): darkest inside, fading out a little past its edges, so a 3D prop
/// sits on the ground on every side, not only where its cast shadow falls.
pub fn contact_shadow(r: Rect, alpha: f32) {
    let m = (r.w.min(r.h) * 0.3).clamp(2.0, 10.0);
    let inner = Rect::new(r.x + m * 0.5, r.y + m * 0.5, (r.w - m).max(1.0), (r.h - m).max(1.0));
    let outer = Rect::new(r.x - m, r.y - m, r.w + 2.0 * m, r.h + 2.0 * m);
    let v = |x: f32, y: f32, a: f32| gfx::models::Vertex::new(x, y, 0.0, 0.0, 0.0, Color::new(0.0, 0.0, 0.0, a));
    let corners = |q: Rect, a: f32| [v(q.x, q.y, a), v(q.right(), q.y, a), v(q.right(), q.bottom(), a), v(q.x, q.bottom(), a)];
    let mut vertices = corners(inner, alpha).to_vec();
    vertices.extend(corners(outer, 0.0));
    let mut indices: Vec<u16> = vec![0, 1, 2, 0, 2, 3];
    for k in 0..4u16 {
        let (i0, i1, o0, o1) = (k, (k + 1) % 4, 4 + k, 4 + (k + 1) % 4);
        indices.extend_from_slice(&[i0, o0, o1, i0, o1, i1]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// [`contact_shadow`] under something round standing on the ellipse inside rectangle `r` (a
/// round building): darkest inside, fading out a little past its edge all round.
pub fn contact_round(r: Rect, alpha: f32) {
    const N: u16 = 40;
    let m = (r.w.min(r.h) * 0.3).clamp(2.0, 10.0);
    let (c, radii) = (r.center(), vec2(r.w, r.h) / 2.0);
    let (inner, outer) = ((radii - m * 0.5).max(Vec2::splat(0.5)), radii + m);
    let v = |p: Vec2, a: f32| gfx::models::Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.0, 0.0, a));
    let mut vertices = vec![v(c, alpha)];
    let mut indices = Vec::with_capacity(N as usize * 9);
    for k in 0..N {
        let d = Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU);
        vertices.push(v(c + d * inner, alpha));
        vertices.push(v(c + d * outer, 0.0));
    }
    for k in 0..N {
        let (i0, o0, i1, o1) = (1 + 2 * k, 2 + 2 * k, 1 + 2 * ((k + 1) % N), 2 + 2 * ((k + 1) % N));
        indices.extend_from_slice(&[0, i0, i1, i0, o0, o1, i0, o1, i1]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// The map's border fading into `color` (the background past the edge) over `band` world pixels,
/// for a map `w` × `h` pixels; drawn on the ground (through the ground camera).
pub fn border_fade(w: f32, h: f32, band: f32, color: Color) {
    let band = band.min(w / 2.0).min(h / 2.0);
    if band <= 0.0 {
        return;
    }
    let clear = Color { a: 0.0, ..color };
    // Each side: the edge (full colour) and the inner line (clear), corners shared.
    let outer = [vec2(0.0, 0.0), vec2(w, 0.0), vec2(w, h), vec2(0.0, h)];
    let inner = [vec2(band, band), vec2(w - band, band), vec2(w - band, h - band), vec2(band, h - band)];
    let v = |p: Vec2, c: Color| gfx::models::Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c);
    let mut vertices = Vec::with_capacity(8);
    for k in 0..4 {
        vertices.push(v(outer[k], color));
        vertices.push(v(inner[k], clear));
    }
    let mut indices = Vec::with_capacity(24);
    for k in 0..4u16 {
        let (o0, i0, o1, i1) = (2 * k, 2 * k + 1, 2 * ((k + 1) % 4), 2 * ((k + 1) % 4) + 1);
        indices.extend_from_slice(&[o0, o1, i1, o0, i1, i0]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Something to draw in depth order: its footprint on the ground (world pixels; a point is a
/// zero-sized box) and the depth of its feet ([`depth`]) for ties.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    pub rect: Rect,
    pub depth: f32,
    /// How high above the ground its underside is (world pixels): 0 for what stands on the
    /// ground, a roof alone as high as the walls it rests on. What is raised is drawn after
    /// what stands under it.
    pub base: f32,
}

impl Footprint {
    /// A footprint `w` × `h` whose front edge's middle is `feet` (the anchor of props).
    pub fn at_feet(feet: Vec2, w: f32, h: f32) -> Self {
        Self { rect: Rect::new(feet.x - w / 2.0, feet.y - h, w, h), depth: depth(feet), base: 0.0 }
    }

    /// The same, its underside `base` world pixels above the ground (a roof without walls).
    pub fn raised(self, base: f32) -> Self {
        Self { base: base.max(0.0), ..self }
    }

    /// The horizontal screen span (projected x) of the footprint.
    fn span(&self) -> (f32, f32) {
        let r = &self.rect;
        (r.x - r.bottom(), r.right() - r.y)
    }
}

/// Whether `a` must be drawn before `b` (`Some(true)`), after it (`Some(false)`), or either way.
/// Boxes side by side on the screen never overlap, so only those sharing screen columns are
/// ordered: the one wholly west or wholly north of the other is farther away.
fn before(a: &Footprint, b: &Footprint) -> Option<bool> {
    let (a0, a1) = a.span();
    let (b0, b1) = b.span();
    if a1 <= b0 || b1 <= a0 {
        return None;
    }
    let (ra, rb) = (&a.rect, &b.rect);
    if ra.right() <= rb.x || ra.bottom() <= rb.y {
        Some(true)
    } else if rb.right() <= ra.x || rb.bottom() <= ra.y {
        Some(false)
    } else if (a.base > 0.0) != (b.base > 0.0) {
        // One of them is overhead (a roof alone over walls, over who stands inside): it covers
        // what stands under it, wherever in its footprint that is.
        Some(b.base > 0.0)
    } else {
        // Overlapping footprints (a character on a rug, in a doorway): by their feet.
        Some(a.depth <= b.depth)
    }
}

/// Whether `b` is drawn after (in front of) `a`, as [`order`] puts two of them: box to box where
/// they share screen columns, else by depth. (What the pointer finds asks this: the one drawn in
/// front is what is seen.)
pub fn drawn_over(a: &Footprint, b: &Footprint) -> bool {
    before(a, b).unwrap_or(a.depth <= b.depth)
}

/// The drawing order of `items` (indices): farther first. Only pairs with a footprint wider than
/// `point` (pixels) are compared box to box; points among themselves go by depth.
pub fn order(items: &[Footprint], point: f32) -> Vec<usize> {
    let n = items.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| items[a].depth.total_cmp(&items[b].depth));
    let big: Vec<usize> = idx.iter().copied().filter(|&i| items[i].rect.w > point || items[i].rect.h > point).collect();
    if big.is_empty() {
        return idx;
    }
    // Edges a -> b (a before b) for pairs with a big footprint whose order differs from depth.
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut need = vec![0usize; n];
    let is_big = {
        let mut v = vec![false; n];
        for &i in &big {
            v[i] = true;
        }
        v
    };
    for &b in &big {
        for o in 0..n {
            if o == b || (is_big[o] && o < b) {
                continue;
            }
            if let Some(first) = before(&items[b], &items[o]) {
                let (x, y) = if first { (b, o) } else { (o, b) };
                after[x].push(y);
                need[y] += 1;
            }
        }
    }
    // Points among themselves keep their depth order: chain them.
    let points: Vec<usize> = idx.iter().copied().filter(|&i| !is_big[i]).collect();
    for w in points.windows(2) {
        after[w[0]].push(w[1]);
        need[w[1]] += 1;
    }
    // Kahn's order, nearest-depth first among the ready ones; what a cycle leaves goes by depth.
    let mut rank = vec![0usize; n];
    for (r, &i) in idx.iter().enumerate() {
        rank[i] = r;
    }
    let mut ready: std::collections::BTreeSet<(usize, usize)> = (0..n).filter(|&i| need[i] == 0).map(|i| (rank[i], i)).collect();
    let mut out = Vec::with_capacity(n);
    let mut done = vec![false; n];
    while out.len() < n {
        let next = match ready.pop_first() {
            Some((_, i)) => i,
            None => {
                // A cycle: take the farthest one left.
                let i = *idx.iter().find(|&&i| !done[i]).expect("items left");
                need[i] = 0;
                i
            }
        };
        if done[next] {
            continue;
        }
        done[next] = true;
        out.push(next);
        for &y in &after[next] {
            if !done[y] {
                need[y] = need[y].saturating_sub(1);
                if need[y] == 0 {
                    ready.insert((rank[y], y));
                }
            }
        }
    }
    out
}

/// `order` with each item that something holds (`held_by[i]`: wares on a counter, a window on a
/// wall piece) moved to right after its holder, the held ones of a holder in the order they came;
/// the others keep their order. (A window's feet are its wall piece's: their depths tie, and by
/// their footprints alone either may come first.)
pub fn after_holders(order: &[usize], held_by: &[Option<usize>]) -> Vec<usize> {
    let mut out = Vec::with_capacity(order.len());
    let mut held: Vec<Vec<usize>> = vec![Vec::new(); held_by.len()];
    for &i in order {
        match held_by.get(i).copied().flatten() {
            Some(h) if h != i && h < held.len() => held[h].push(i),
            _ => out.push(i),
        }
    }
    let mut k = 0;
    while k < out.len() {
        let i = out[k];
        let mine = std::mem::take(&mut held[i]);
        out.splice(k + 1..k + 1, mine);
        k += 1;
    }
    // (A holder not in `order`: what it holds goes at the end.)
    out.extend(held.into_iter().flatten());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View { target: vec2(320.0, 240.0), scale: 2.0, screen: vec2(1280.0, 720.0) }
    }

    /// The view follows the window as decided: a tile 96 x 48 at 720 high, 144 x 72 at 1080, the
    /// art's detail at 1440; up to half again as much world above that; then it grows again. A
    /// wide window shows more at its sides; a narrow one as much across as a 16:9 one.
    #[test]
    fn the_view_follows_the_windows_size() {
        let tile = |w: f32, h: f32| 64.0 * normal_scale(w, h);
        assert_eq!(tile(1280.0, 720.0), 96.0);
        assert_eq!(tile(1920.0, 1080.0), 144.0);
        assert_eq!(tile(2560.0, 1440.0), 192.0);
        assert_eq!(tile(3840.0, 2160.0), 192.0, "4K: the same detail, half again as much of the world");
        assert_eq!(tile(7680.0, 4320.0), 384.0, "past half again as much: grows again");
        assert_eq!(tile(3440.0, 1440.0), 192.0, "ultrawide: by the height, more at the sides");
        assert_eq!(tile(1024.0, 768.0), tile(1024.0, 576.0), "4:3: as much across as 16:9");
        // Between the steps it changes smoothly with the height.
        assert!(tile(1600.0, 900.0) > 96.0 && tile(1600.0, 900.0) < 144.0);
    }

    #[test]
    fn what_something_holds_is_drawn_right_after_it() {
        // (0 the hero, 1 a wall piece, 2 its window, 3 a counter, 4 and 5 its wares, 6 a barrel.)
        let held = [None, None, Some(1), None, Some(3), Some(3), None];
        // The window came before its wall (their depths tie), the wares on both sides of the hero.
        assert_eq!(after_holders(&[2, 1, 4, 0, 3, 6, 5], &held), vec![1, 2, 0, 3, 4, 5, 6]);
        // Already right after: unchanged.
        assert_eq!(after_holders(&[0, 1, 2, 3, 4, 5, 6], &held), vec![0, 1, 2, 3, 4, 5, 6]);
        // Nothing held: unchanged.
        assert_eq!(after_holders(&[6, 5, 4], &[None; 7]), vec![6, 5, 4]);
    }

    fn tile(x: f32, y: f32) -> Rect {
        Rect::new(x * 32.0, y * 32.0, 32.0, 32.0)
    }

    /// The hero in the middle of tile 5, 5.
    const HERO: Vec2 = vec2(176.0, 176.0);

    #[test]
    fn only_blocks_in_front_of_the_hero_are_cut() {
        // The wall right south of the hero and the one right east of them hide them.
        assert!(hides(tile(5.0, 6.0), 48.0, HERO, false));
        assert!(hides(tile(6.0, 5.0), 48.0, HERO, false));
        // The walls behind (north, west, and north-west) never, however high and near.
        for t in [tile(5.0, 4.0), tile(4.0, 5.0), tile(4.0, 4.0), tile(6.0, 4.0), tile(4.0, 6.0)] {
            assert!(!hides(t, 200.0, HERO, false), "{t:?}");
            assert!(!hides(t, 200.0, HERO, true), "{t:?}");
        }
        // Far away in front: left standing.
        assert!(!hides(tile(5.0, 20.0), 48.0, HERO, false));
        assert!(!hides(tile(12.0, 12.0), 48.0, HERO, false));
    }

    #[test]
    fn a_block_covers_the_ground_its_box_is_drawn_over() {
        // A wall 48 high on the tile south of the hero's: drawn over the hero's feet and over the
        // ground just north-west of its foot, not over its own south side nor anything behind its
        // box (two tiles north) nor anything it isn't drawn after (west of it).
        let wall = tile(5.0, 6.0);
        assert!(covers(wall, 48.0, HERO) && covers(wall, 48.0, vec2(184.0, 190.0)));
        assert!(!covers(wall, 48.0, vec2(176.0, 230.0)) && !covers(wall, 48.0, vec2(176.0, 120.0)) && !covers(wall, 48.0, vec2(150.0, 300.0)));
        // Flat, it covers only its own footprint's ground.
        assert!(!covers(wall, 0.0, HERO));
    }

    #[test]
    fn a_south_wall_is_cut_where_it_covers_the_hero_not_beside() {
        // The wall the row south of the hero: on the screen it runs down to the right. The pieces
        // whose boxes cover the figure or the room around its feet go down; three and more tiles
        // east of the hero they are beside the figure and stay, as everything west of it does.
        let row: Vec<bool> = (-3..=8).map(|k| hides(tile(5.0 + k as f32, 6.0), 48.0, HERO, false)).collect();
        let cut: Vec<i32> = (-3..=8).zip(&row).filter(|(_, c)| **c).map(|(k, _)| k).collect();
        assert_eq!(cut, vec![0, 1, 2, 3], "{row:?}");
        // The same wall two rows further south: only what rises over the feet (the tiles
        // south-east of them, straight below on the screen).
        let cut: Vec<i32> = (-3..=8).filter(|&k| hides(tile(5.0 + k as f32, 8.0), 48.0, HERO, false)).collect();
        assert!(!cut.is_empty() && cut.iter().all(|k| (1..=4).contains(k)), "{cut:?}");
        // A low counter in front of the hero two rows south covers nothing: the same tiles, fewer.
        let low: Vec<i32> = (-3..=8).filter(|&k| hides(tile(5.0 + k as f32, 8.0), 24.0, HERO, false)).collect();
        assert!(low.len() < cut.len(), "{low:?} {cut:?}");
        // An east wall is the same turned: the column east of the hero, down to three tiles south.
        let cut: Vec<i32> = (-3..=8).filter(|&k| hides(tile(6.0, 5.0 + k as f32), 48.0, HERO, false)).collect();
        assert_eq!(cut, vec![0, 1, 2, 3]);
    }

    #[test]
    fn a_cut_block_stays_cut_until_the_hero_is_clearly_out() {
        // Walking west along a south wall, a piece east of the hero is cut while the room around
        // the figure reaches it; once cut it stays down a little further: where it would just
        // have been left standing it is still held down, and only clearly beyond it goes back up.
        for (piece, step) in [(tile(8.0, 6.0), vec2(-1.0, 0.0)), (tile(7.0, 8.0), vec2(0.0, -1.0))] {
            assert!(hides(piece, 48.0, HERO, false), "{piece:?}");
            let free = (0..400).map(|d| HERO + step * d as f32).find(|feet| !hides(piece, 48.0, *feet, false)).expect("left standing further on");
            assert!(hides(piece, 48.0, free, true), "held: still cut just past where it would go up ({piece:?})");
            assert!(!hides(piece, 48.0, free + step * (HOLD * 2.0), true), "clearly out: back up ({piece:?})");
        }
        // Once wholly west or north of the feet it is behind the hero: never cut, held or not.
        assert!(!hides(tile(5.0, 6.0), 48.0, HERO + vec2(17.0, 0.0), true));
    }

    #[test]
    fn a_run_of_wall_goes_down_together() {
        // A south wall of eight pieces; the hero covered by pieces 3 and 4: the run takes one more
        // on each side, and a piece left standing between two cut ones goes down too.
        let wall: Vec<Rect> = (0..8).map(|k| tile(k as f32, 6.0)).collect();
        let all = [true; 8];
        let bare = [false, false, false, true, true, false, false, false];
        assert_eq!(with_runs(&wall, &bare, &all, 1), vec![false, false, true, true, true, true, false, false]);
        assert_eq!(with_runs(&wall, &bare, &all, 0), bare.to_vec());
        let gap = [false, true, false, true, false, false, false, false];
        assert_eq!(with_runs(&wall, &gap, &all, 1), vec![true, true, true, true, true, false, false, false]);
        // Only what may go down (in front of the hero): the piece behind them stays.
        let may = [false, false, false, true, true, true, true, true];
        assert_eq!(with_runs(&wall, &bare, &may, 1), vec![false, false, false, true, true, true, false, false]);
        // Another row or a block not touching it is no part of the run.
        let other = [tile(4.0, 7.0), tile(9.0, 6.0), tile(3.0, 6.0)];
        assert_eq!(with_runs(&other, &[false, false, true], &[true; 3], 1), vec![false, false, true]);
        // A thin wall's pieces (32 x 8) in a column join as well.
        let column: Vec<Rect> = (0..4).map(|k| Rect::new(24.0, 64.0 + 32.0 * k as f32, 8.0, 32.0)).collect();
        assert_eq!(with_runs(&column, &[false, false, true, false], &[true; 4], 1), vec![false, true, true, true]);
    }

    #[test]
    fn a_tile_is_a_64_by_32_diamond() {
        let (a, b, c, d) = (project(vec2(0.0, 0.0)), project(vec2(32.0, 0.0)), project(vec2(32.0, 32.0)), project(vec2(0.0, 32.0)));
        assert_eq!(b - d, vec2(64.0, 0.0));
        assert_eq!(c - a, vec2(0.0, 32.0));
    }

    #[test]
    fn projection_round_trips() {
        for p in [vec2(0.0, 0.0), vec2(17.0, -3.5), vec2(1000.0, 64.0)] {
            assert!(unproject(project(p)).distance(p) < 1e-4);
            let v = view();
            assert!(v.to_world(v.to_screen(p)).distance(p) < 1e-3);
        }
        assert_eq!(view().to_screen(vec2(320.0, 240.0)), vec2(640.0, 360.0));
    }

    #[test]
    fn screen_up_walks_north_west() {
        let up = screen_dir_to_world(vec2(0.0, -1.0));
        assert!(up.x < 0.0 && up.y < 0.0 && (up.x - up.y).abs() < 1e-5);
        let right = screen_dir_to_world(vec2(1.0, 0.0));
        assert!(right.x > 0.0 && right.y < 0.0);
        assert!(world_dir_to_screen(vec2(1.0, 1.0)).distance(vec2(0.0, 1.0)) < 1e-5);
    }

    #[test]
    fn two_keys_walk_along_a_row_of_tiles() {
        // Up and right: the map's north (one column of tiles); down and left: south; and so on.
        assert!(keys_to_world(vec2(1.0, -1.0)).distance(vec2(0.0, -1.0)) < 1e-5);
        assert!(keys_to_world(vec2(-1.0, 1.0)).distance(vec2(0.0, 1.0)) < 1e-5);
        assert!(keys_to_world(vec2(1.0, 1.0)).distance(vec2(1.0, 0.0)) < 1e-5);
        assert!(keys_to_world(vec2(-1.0, -1.0)).distance(vec2(-1.0, 0.0)) < 1e-5);
        // One key: straight along the screen as before.
        assert_eq!(keys_to_world(vec2(0.0, -1.0)), screen_dir_to_world(vec2(0.0, -1.0)));
        assert_eq!(keys_to_world(Vec2::ZERO), Vec2::ZERO);
    }

    #[test]
    fn the_upright_camera_puts_the_feet_where_the_ground_shows_them() {
        let v = view();
        let feet = vec2(400.0, 300.0);
        let cam = v.upright(feet);
        // A plain camera: screen = (p - target) * u + centre.
        let u = cam.zoom.x * v.screen.x / 2.0;
        let s = (feet - cam.target) * u + v.screen / 2.0;
        assert!(s.distance(v.to_screen(feet)) < 1e-3);
        assert!((u - v.upright_scale()).abs() < 1e-4);
        // A head 40 px up is straight above on the screen.
        let head = (feet - vec2(0.0, 40.0) - cam.target) * u + v.screen / 2.0;
        assert!((head.x - s.x).abs() < 1e-3 && (s.y - head.y - 40.0 * u).abs() < 1e-3);
    }

    fn point(x: f32, y: f32) -> Footprint {
        Footprint { rect: Rect::new(x, y, 0.0, 0.0), depth: depth(vec2(x, y)), base: 0.0 }
    }

    fn pos(order: &[usize], i: usize) -> usize {
        order.iter().position(|&k| k == i).unwrap()
    }

    #[test]
    fn a_character_beside_a_building_is_drawn_after_it() {
        // A house 224 x 160 with its front edge's middle at (500, 500); someone east of it, near
        // its back (north-east) corner: their feet have a smaller x + y than the house's front,
        // yet they stand in front of the east wall.
        let house = Footprint::at_feet(vec2(500.0, 500.0), 224.0, 160.0);
        let east = point(630.0, 360.0);
        assert!(east.depth < house.depth);
        let o = order(&[house, east], 8.0);
        assert!(pos(&o, 0) < pos(&o, 1));
        // Someone behind it (north) is drawn first.
        let north = point(500.0, 320.0);
        let o = order(&[house, north], 8.0);
        assert!(pos(&o, 1) < pos(&o, 0));
        // And someone south-west in front of it, after.
        let front = point(420.0, 530.0);
        let o = order(&[house, front], 8.0);
        assert!(pos(&o, 0) < pos(&o, 1));
    }

    #[test]
    fn a_roof_alone_is_drawn_after_what_stands_under_it() {
        // A roof over a room of 5 x 5 tiles, as high as its walls; wall pieces in its southern
        // and eastern rows, and someone inside near the south-east corner: all of them have
        // their feet nearer than the roof's (the middle of its front edge), yet it covers them.
        let roof = Footprint::at_feet(vec2(480.0, 480.0), 160.0, 160.0).raised(48.0);
        let south_east_wall = Footprint::at_feet(vec2(544.0, 480.0), 32.0, 32.0);
        let east_wall = Footprint::at_feet(vec2(544.0, 400.0), 32.0, 32.0);
        let inside = point(540.0, 470.0);
        assert!(south_east_wall.depth > roof.depth && inside.depth > roof.depth);
        for under in [south_east_wall, east_wall, inside] {
            let o = order(&[roof, under], 8.0);
            assert!(pos(&o, 1) < pos(&o, 0), "{under:?}");
        }
        // What stands in front of it, outside its footprint, is drawn after it as before.
        let front = Footprint::at_feet(vec2(480.0, 520.0), 32.0, 32.0);
        let o = order(&[roof, front], 8.0);
        assert!(pos(&o, 0) < pos(&o, 1));
        // Two roofs that overlap go by their feet, as two things on the ground do.
        let other = Footprint::at_feet(vec2(520.0, 500.0), 160.0, 160.0).raised(48.0);
        let o = order(&[other, roof], 8.0);
        assert!(pos(&o, 1) < pos(&o, 0));
    }

    #[test]
    fn points_keep_their_depth_order() {
        let items = [point(10.0, 10.0), point(0.0, 0.0), point(5.0, 30.0)];
        assert_eq!(order(&items, 8.0), vec![1, 0, 2]);
    }

    #[test]
    fn far_apart_on_screen_needs_no_order() {
        let a = Footprint::at_feet(vec2(0.0, 1000.0), 64.0, 64.0);
        let b = Footprint::at_feet(vec2(1000.0, 0.0), 64.0, 64.0);
        assert!(before(&a, &b).is_none());
    }
}
