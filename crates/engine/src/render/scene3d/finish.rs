//! The end of a frame's collecting ([`finish`]): everything asked for becomes instances, the shadow map, the water's reflections and the
//! scene are drawn, and laid over the screen; the figures' part of it ([`figures`]) and the flat things' depth ([`card_bias`]).

use super::*;

/// How far a flat thing stands nearer the camera than its anchor for the depth test (world
/// pixels) at least: a figure has a body, and a mesh at its feet (a counter's foot) shouldn't
/// swallow it. Along the view's own direction, so it lands on the same pixels.
pub const CARD_DEPTH: f32 = 10.0;

/// How far at most ([`card_bias`]): a figure in a doorway is in front of the door, not of the
/// house's front wall.
pub const CARD_REACH: f32 = 48.0;

/// What stands as a box in the scene (a prop's model, a block), as the flat things' depth asks
/// it ([`card_bias`]): the screen rectangle it covers, the depth of its nearest and furthest
/// corner (along the view: larger is nearer), the ground it stands over and its number in the
/// depth order.
#[derive(Clone, Copy, Debug)]
struct Seen {
    rect: Rect,
    front: f32,
    back: f32,
    ground: Rect,
    seq: u32,
    /// A live figure: what is drawn flat inside it after it (its shadow, what it drops) isn't pushed
    /// in front of it.
    figure: bool,
}

/// A flat thing as [`card_bias`] asks it: its screen rectangle, its anchor (on the ground and on
/// the screen), its number in the depth order.
#[derive(Clone, Copy, Debug)]
struct FlatAt {
    rect: Rect,
    anchor: Vec2,
    at: Vec2,
    seq: u32,
}

/// Over how many world pixels before the first lamp left out of the list a listed one's side light fades ([`side_light`]).
const LAMPS_END: f32 = 96.0;

/// An ambient light under this is none (the shader's `least` in `lamps`).
const BLACK: f32 = 0.02;

/// How much a listed lamp `far` from the view's middle lights surfaces from its side (1 wholly, 0 as its circle in the light
/// map alone), the first lamp left out being `end` away (none: all fit, or the map isn't black): a lamp comes into the list and leaves it as the camera moves
/// without a jump.
fn side_light(far: f32, end: Option<f32>) -> f32 {
    end.map_or(1.0, |e| ((e - far) / LAMPS_END).clamp(0.0, 1.0))
}

/// Whether two screen rectangles share more than a hair.
fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5
}

/// How far flat thing `f` is pushed toward the camera (world pixels, [`CARD_DEPTH`] ..
/// [`CARD_REACH`]) so that it shows as the depth order drew it: in front of every flat thing drawn
/// before it that it covers on the screen (`before`: their screen rectangles and planes' keys), in
/// front of what stands as a box drawn before it where it stands inside that box (a peddler on his
/// sack), and behind what stands as a box drawn after it. Where those disagree, the later box
/// wins. Its key: the plane's depth along the view on any screen row is `key - back.y * row / k`,
/// so of two flat things the one with the larger key is in front everywhere.
fn card_bias(f: &FlatAt, before: &[(Rect, f32)], seen: &[Seen], back: Vec3, k: f32) -> (f32, f32) {
    let a3 = vec3(f.anchor.x, 0.0, f.anchor.y);
    let d = a3.dot(back);
    let key0 = d + back.y * f.at.y / k;
    let mut lower = CARD_DEPTH;
    for (r, key) in before {
        if overlap(*r, f.rect) {
            lower = lower.max(key + 0.5 - key0);
        }
    }
    let mut upper = f32::MAX;
    for s in seen {
        if !overlap(s.rect, f.rect) {
            continue;
        }
        let inside = s.ground.x - 2.0 <= f.anchor.x && f.anchor.x <= s.ground.right() + 2.0 && s.ground.y - 2.0 <= f.anchor.y && f.anchor.y <= s.ground.bottom() + 2.0;
        if s.seq <= f.seq && inside && !s.figure {
            // (Its lowest row in front of the box's nearest corner.)
            lower = lower.max(s.front + 0.5 - d - back.y * (f.at.y - f.rect.bottom()) / k);
        } else if s.seq > f.seq && !inside {
            upper = upper.min(s.back - 0.5 - d);
        }
    }
    let mut bias = lower.min(CARD_REACH);
    if bias > upper {
        bias = upper.max(0.0);
    }
    (bias, key0 + bias)
}

/// Ends collecting: draws the scene and lays it over the screen (premultiplied), the lit panes'
/// marks into the screen's alpha. The caller sets its camera again afterwards. Nothing when
/// [`begin`] wasn't called or the pass can't be made.
pub fn finish(assets: &super::Assets, sky: Sky) -> Option<Stats> {
    CAPTURING.with(|c| c.set(false));
    let loose = gfx::scene::end_capture();
    let cap = CAPTURE.with(|c| c.borrow_mut().take())?;
    let _t = crate::perf::span("scene3d");
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = Some(State::new()?);
        }
        let st = s.as_mut()?;
        if st.generation != assets.generation {
            st.meshes.clear();
            st.boxes.clear();
            st.figure_meshes.clear();
            st.generation = assets.generation;
        }
        // The models took another texture detail: each mesh its texture at it (made already).
        if st.detail != assets.models.detail_stamp() {
            st.detail = assets.models.detail_stamp();
            for (id, entry) in st.meshes.iter_mut() {
                let Some(e) = entry else { continue };
                if let Some(t) = assets.models.still_texture_now(id).filter(|t| e.texture.as_ref() != Some(t)) {
                    *e = Rc::new(Entry { texture: Some(t), ..(**e).clone() });
                }
            }
        }
        let opts = options();
        // (Nothing sways in the wind inside a building.)
        let indoors = sky.indoors || INDOORS.with(|i| i.get());
        let v = cap.view;
        let vp = view_matrix(&v);
        let (right, cam_up, back) = camera_axes();
        let us = v.upright_scale();
        let k = us * model::ELEVATION.to_radians().cos();
        let to_px = |p: Vec3| {
            let c = vp * p.extend(1.0);
            vec2((c.x + 1.0) * 0.5 * v.screen.x, (1.0 - c.y) * 0.5 * v.screen.y)
        };
        let seen_of = |corners: &[Vec3], seq: u32| {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (mut glo, mut ghi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (mut front, mut far) = (f32::MIN, f32::MAX);
            for &p in corners {
                let s = to_px(p);
                (lo, hi) = (lo.min(s), hi.max(s));
                (glo, ghi) = (glo.min(vec2(p.x, p.z)), ghi.max(vec2(p.x, p.z)));
                (front, far) = (front.max(p.dot(back)), far.min(p.dot(back)));
            }
            Seen { rect: Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y), front, back: far, ground: Rect::new(glo.x, glo.y, ghi.x - glo.x, ghi.y - glo.y), seq, figure: false }
        };
        let mut stats = Stats::default();
        let mut instances: Vec<Instance> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut faded: Vec<Group> = Vec::new();
        let mut seen: Vec<Seen> = Vec::new();
        // What is outlined ([`outline`]): drawn again into the mask after everything, its screen
        // rectangles (the cards'; the rest's come from `seen`).
        let mut outlines: Vec<OutlineDraw> = Vec::new();
        let mut outline_rects: Vec<Rect> = Vec::new();
        // The props: one draw per model with its copies (the see-through ones apart, and those
        // that cast no shadow). (In the list of what is see-through, `casts` is whether its depth
        // casts its shadow.)
        let quiet = |seq: u32| cap.quiet.contains(&seq);
        // (The model, its part, see-through, casting no shadow; its copies. What lies flat casts
        // none.)
        #[allow(clippy::type_complexity)]
        let mut by_model: Vec<(String, Option<usize>, bool, bool, Vec<&Solid>)> = Vec::new();
        let mut at: HashMap<(&str, Option<usize>, bool, bool), usize> = HashMap::new();
        for s in &cap.solids {
            let key = (s.model.as_str(), s.part, see_through(s.tint), s.lie || quiet(s.seq));
            match at.get(&key) {
                Some(&k) => by_model[k].4.push(s),
                None => {
                    at.insert(key, by_model.len());
                    by_model.push((s.model.clone(), s.part, key.2, key.3, vec![s]));
                }
            }
        }
        for (id, part, thin, still, list) in &by_model {
            let Some(e) = st.entry(&assets.models, id) else { continue };
            // (A part: its own indices, standing in its own box; one the model hasn't: nothing.)
            let (range, bounds, triangles) = match part {
                Some(k) => match e.parts.get(*k) {
                    Some((r, b)) => (Some(r.clone()), *b, (r.end - r.start) as u64 / 3),
                    None => continue,
                },
                None => (None, e.bounds, e.triangles),
            };
            let start = instances.len() as u32;
            for s in list {
                // (Lying flat: under everything, so nothing standing is pushed in front of it; lit
                // as the ground, `vs_main`'s extra.z.)
                if s.lie {
                    let scale = e.bounds.scale.max(1e-6);
                    let m = solid_matrix(s.origin, s.yaw, s.flip, &e.bounds) * lying_matrix(&e.bounds, 0.05 / scale, LYING_HEIGHT / scale);
                    instances.push(Instance { model: cols(m), tint: rgba(s.tint), extra: [0.0, 0.0, -1.0, 0.0], ..Default::default() });
                    continue;
                }
                let m = Mat4::from_translation(Vec3::Y * cap.lift_of(s.seq)) * solid_matrix(s.origin, s.yaw, s.flip, &e.bounds);
                seen.push(seen_of(&bounds.corners(m), s.seq));
                // (In the wind: how far the top sways, where the foot is and how high the top
                // stands, world pixels; `vs_main`'s `swayed`.)
                let wind = if s.wind > 0.0 && !indoors { [s.wind, m.w_axis.y + e.bounds.lo.y * e.bounds.scale, ((e.bounds.hi.y - e.bounds.lo.y) * e.bounds.scale).max(1.0), 0.0] } else { [0.0; 4] };
                let inst = Instance { model: cols(m), tint: rgba(s.tint), extra: [e.grounded as u8 as f32, 0.0, 0.0, 0.0], skin: wind };
                if let Some(&ch) = cap.outlined.get(&s.seq) {
                    outlines.push(OutlineDraw { mesh: e.mesh.clone(), texture: e.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: range.clone(), kind: Kind::Outline });
                }
                instances.push(inst);
            }
            stats.solids += list.len();
            stats.models += 1;
            stats.triangles += triangles * list.len() as u64;
            stats.faded += if *thin { list.len() } else { 0 };
            let g = Group { mesh: e.mesh.clone(), texture: e.texture.clone(), instances: start..instances.len() as u32, kind: Kind::Solid, casts: !still, part: range };
            if *thin { faded.push(g) } else { groups.push(g) }
        }
        // Blocks: a unit box per picture, sized by its instance.
        let mut boxes: Vec<BoxGroup> = Vec::new();
        let mut box_at: HashMap<(usize, bool, bool), usize> = HashMap::new();
        for b in &cap.blocks {
            let mesh = st.unit_box(b.texture.as_ref(), b.src);
            let key = (Rc::as_ptr(&mesh) as usize, see_through(b.tint), quiet(b.seq));
            let c = b.footprint.center();
            let m = Mat4::from_translation(vec3(c.x, cap.lift_of(b.seq), c.y)) * Mat4::from_scale(vec3(b.footprint.w, b.height, b.footprint.h));
            let unit = Bounds { lo: vec3(-0.5, 0.0, -0.5), hi: vec3(0.5, 1.0, 0.5), scale: 1.0, yaw: 0.0 };
            seen.push(seen_of(&unit.corners(m), b.seq));
            let inst = Instance { model: cols(m), tint: rgba(b.tint), extra: [0.0, 1.0, 0.0, 0.0], ..Default::default() };
            if let Some(&ch) = cap.outlined.get(&b.seq) {
                outlines.push(OutlineDraw { mesh: mesh.clone(), texture: b.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::Outline });
            }
            match box_at.get(&key) {
                Some(&i) => boxes[i].4.push(inst),
                None => {
                    box_at.insert(key, boxes.len());
                    boxes.push((mesh, b.texture.clone(), key.1, key.2, vec![inst]));
                }
            }
        }
        stats.blocks = cap.blocks.len();
        for (mesh, texture, thin, still, list) in boxes {
            let start = instances.len() as u32;
            stats.faded += if thin { list.len() } else { 0 };
            instances.extend(list);
            let g = Group { mesh, texture, instances: start..instances.len() as u32, kind: Kind::Solid, casts: !still, part: None };
            if thin { faded.push(g) } else { groups.push(g) }
        }
        // Live figures: their meshes skinned by their bones, one draw per mesh and look with its
        // copies (see-through ones and hit flashes apart).
        let Figures { bones, flashes, boxes, outlines: figure_outlines } = figures(st, assets, &cap, v, (right, cam_up), k, if indoors { crate::map::Wind::CALM } else { sky.wind }, &mut instances, &mut groups, &mut faded, &mut stats);
        outlines.extend(figure_outlines);
        seen.extend(boxes.iter().map(|(c, seq)| Seen { figure: true, ..seen_of(c, *seq) }));
        // The ground: its chunks with their materials and what lies on them (the flats' layer), a
        // plane a hair lower under the rest of what is seen (the flats alone), both receiving the
        // shadows. Without the chunks (the ground drawn on the screen before) a plane that only
        // shades.
        // (Six tiles round what is seen, in steps of eight tiles: the shadow map's region stays
        // while the view moves a little, and the map needn't be drawn again.)
        let seen_ground = v.visible();
        let step = 8.0 * 32.0;
        let (lo, hi) = (((vec2(seen_ground.x, seen_ground.y) - 6.0 * 32.0) / step).floor() * step, ((vec2(seen_ground.right(), seen_ground.bottom()) + 6.0 * 32.0) / step).ceil() * step);
        let region = Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y);
        let (ground, flats) = LAYERS.with(|l| {
            let mut l = l.borrow_mut();
            let flats = l.flats_drawn.then(|| l.flats.clone()).flatten();
            l.flats_drawn = false;
            (l.ground.take(), flats)
        });
        let plane = |y: f32| Mat4::from_translation(vec3(region.x, y, region.y)) * Mat4::from_scale(vec3(region.w, 1.0, region.h));
        let mut extras: Vec<Texture2D> = Vec::new();
        // The map's water field (`render::water`) and the chunks' instances (the glow is drawn on them).
        let mut water: Option<std::rc::Rc<super::water::Field>> = None;
        let mut chunk_draws: Vec<(Texture2D, u32)> = Vec::new();
        // (The flats on the screen when no chunk takes them.)
        let mut flats_on_screen = flats.clone();
        if let Some(g) = &ground {
            // (On a map with chasms the chunks cut them out: `tint.w` 2, `fs_terrain`.)
            let cut = if g.chasm.is_some() { 2.0 } else { 1.0 };
            for (texture, origin, size) in &g.chunks {
                instances.push(Instance { model: cols(Mat4::from_translation(vec3(origin.x, 0.0, origin.y)) * Mat4::from_scale(vec3(size.x, 1.0, size.y))), tint: [1.0, 1.0, 1.0, cut], extra: [origin.x, origin.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
                let n = instances.len() as u32;
                groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
                chunk_draws.push((texture.clone(), n - 1));
            }
            water = g.water.clone();
            // The chasms (`render::chasm`): each floor its chunk's ground drawn that deep (`tint`:
            // the cell value, the depth, the floor's code, -1), lava glowing after the light map;
            // the walls solid, faded with depth by the floor's kind (`extra.w`: minus its code,
            // `tint.a` the depth).
            if let Some(ch) = &g.chasm {
                for f in &ch.floors {
                    let Some((texture, origin, _)) = g.chunks.iter().find(|(_, o, _)| *o == f.chunk) else { continue };
                    let m = Mat4::from_translation(vec3(f.rect.x, -f.depth, f.rect.y)) * Mat4::from_scale(vec3(f.rect.w, 1.0, f.rect.h));
                    instances.push(Instance { model: cols(m), tint: [f.value as f32, f.depth, f.floor as f32, -1.0], extra: [origin.x, origin.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
                    let n = instances.len() as u32;
                    groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
                    if f.floor == crate::ground::ChasmFloor::Lava.code() {
                        groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Glow, casts: false, part: None });
                    }
                }
                for w in &ch.walls {
                    instances.push(Instance { model: cols(Mat4::IDENTITY), tint: [1.0, 1.0, 1.0, w.depth], extra: [0.0, 0.0, 0.0, -(w.floor as f32)], ..Default::default() });
                    let n = instances.len() as u32;
                    groups.push(Group { mesh: w.mesh.clone(), texture: Some(w.texture.clone()), instances: n - 1..n, kind: Kind::Solid, casts: true, part: None });
                    if w.floor == crate::ground::ChasmFloor::Lava.code() {
                        groups.push(Group { mesh: w.mesh.clone(), texture: Some(w.texture.clone()), instances: n - 1..n, kind: Kind::Glow, casts: false, part: None });
                    }
                }
                stats.chasm_vertices = ch.vertices;
            }
            // (Below the chasms' floors on a map that has them: it would close them.)
            let under = g.chasm.as_ref().map_or(-0.5, |c| -c.deepest - 1.0);
            instances.push(Instance { model: cols(plane(under)), tint: [1.0; 4], extra: [region.x, region.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
            let n = instances.len() as u32;
            groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(st.nothing.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
            let (ripples, foam) = super::water::textures();
            let field = water.as_ref().map_or_else(|| st.nothing.clone(), |w| w.texture.clone());
            extras = vec![g.atlas.clone(), g.info.clone(), g.noise.clone(), flats.as_ref().map_or_else(|| st.nothing.clone(), |f| f.texture.clone()), field, st.nothing.clone(), ripples, foam];
            stats.chunks = g.chunks.len();
            flats_on_screen = None;
        } else {
            let start = instances.len() as u32;
            instances.push(Instance { model: cols(plane(0.0)), tint: [1.0; 4], extra: [0.0; 4], ..Default::default() });
            groups.push(Group { mesh: st.ground_quad.clone(), texture: None, instances: start..start + 1, kind: Kind::Ground, casts: false, part: None });
        }
        // What is flat (the cards, what was drawn flat), in the order it was drawn: in the
        // upright plane through its anchor that faces the view, so it lands where it was drawn,
        // pushed toward the camera as `card_bias` says.
        let mut flats: Vec<(u32, u8, usize)> = cap.cards.iter().enumerate().map(|(i, c)| (c.slot, 1, i)).chain(loose.iter().enumerate().map(|(i, l)| (l.tag, 0, i))).collect();
        flats.sort_unstable();
        let place = |anchor: Vec2, s: Vec2| {
            let sa = v.to_screen(anchor);
            vec3(anchor.x, 0.0, anchor.y) + right * ((s.x - sa.x) / us) + Vec3::Y * ((sa.y - s.y) / k)
        };
        let mut before: Vec<(Rect, f32)> = Vec::with_capacity(flats.len());
        let mut biases: Vec<f32> = Vec::with_capacity(flats.len());
        let (mut vertices, mut indices): (Vec<Vertex>, Vec<u32>) = (Vec::new(), Vec::new());
        let mut parts: Vec<std::ops::Range<u32>> = Vec::new();
        for &(slot, what, i) in &flats {
            let seq = cap.slots.get(slot as usize).copied().unwrap_or(0);
            let lift = cap.lift_of(seq);
            let (anchor, rect) = if what == 1 {
                let c = &cap.cards[i];
                (c.anchor, c.screen)
            } else {
                let l = &loose[i];
                let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for p in &l.vertices {
                    (lo, hi) = (lo.min(p.position.truncate()), hi.max(p.position.truncate()));
                }
                (cap.anchor_of(seq), Rect::new(lo.x, lo.y, (hi.x - lo.x).max(0.0), (hi.y - lo.y).max(0.0)))
            };
            // (Raised, it shows that much higher; its plane's depth on a screen row is still its
            // anchor's on the ground: `card_bias`'s key.)
            let rect = Rect::new(rect.x, rect.y - lift * k, rect.w, rect.h);
            let f = FlatAt { rect, anchor, at: v.to_screen(anchor), seq };
            let (bias, key) = card_bias(&f, &before, &seen, back, k);
            before.push((rect, key));
            biases.push(bias);
            if what == 0 {
                let l = &loose[i];
                let base = vertices.len() as u32;
                vertices.extend(l.vertices.iter().map(|p| Vertex { position: place(anchor, p.position.truncate()) + Vec3::Y * lift, ..*p }));
                let start = indices.len() as u32;
                indices.extend(l.indices.iter().map(|&j| j + base));
                parts.push(start..indices.len() as u32);
            }
        }
        if !vertices.is_empty() {
            match Rc::get_mut(&mut st.loose) {
                Some(m) => m.set(&vertices, &indices),
                None => st.loose = Rc::new(SceneMesh::new(&vertices, &indices)),
            }
        }
        let mut parts = parts.into_iter();
        let mut last_card: Option<usize> = None;
        for (&(slot, what, i), &bias) in flats.iter().zip(&biases) {
            if what == 1 {
                let c = &cap.cards[i];
                let seq = cap.slots.get(slot as usize).copied().unwrap_or(0);
                let casts = !quiet(seq);
                let up_by = Vec3::Y * cap.lift_of(seq);
                let a3 = vec3(c.anchor.x, 0.0, c.anchor.y) + up_by;
                let p00 = place(c.anchor, vec2(c.screen.x, c.screen.bottom())) + up_by;
                let u = place(c.anchor, vec2(c.screen.right(), c.screen.bottom())) - p00;
                let up = place(c.anchor, vec2(c.screen.x, c.screen.y)) - p00;
                let inst = Instance { model: [[u.x, u.y, u.z, bias], [up.x, up.y, up.z, 0.0], [a3.x, a3.y, a3.z, c.straight as u8 as f32], [p00.x, p00.y, p00.z, 1.0]], tint: rgba(c.tint), extra: c.uv, ..Default::default() };
                if let Some(&ch) = cap.outlined.get(&seq) {
                    outlines.push(OutlineDraw { mesh: st.card_quad.clone(), texture: Some(c.texture.clone()), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::OutlineCard });
                    outline_rects.push(Rect::new(c.screen.x, c.screen.y - cap.lift_of(seq) * k, c.screen.w, c.screen.h));
                }
                instances.push(inst);
                let n = instances.len() as u32;
                match last_card {
                    Some(g) if groups.len() == g + 1 && groups[g].texture.as_ref().map(Texture2D::key) == Some(c.texture.key()) && groups[g].casts == casts => groups[g].instances.end = n,
                    _ => {
                        groups.push(Group { mesh: st.card_quad.clone(), texture: Some(c.texture.clone()), instances: n - 1..n, kind: Kind::Card, casts, part: None });
                        last_card = Some(groups.len() - 1);
                    }
                }
            } else {
                let l = &loose[i];
                let look = match l.look {
                    gfx::scene::Look::Straight => 0.0,
                    gfx::scene::Look::Premultiplied => 1.0,
                    gfx::scene::Look::Silhouette => 2.0,
                };
                instances.push(Instance { model: [[0.0, 0.0, 0.0, bias], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]], tint: [1.0; 4], extra: [look, 0.0, 0.0, 0.0], ..Default::default() });
                let n = instances.len() as u32;
                groups.push(Group { mesh: st.loose.clone(), texture: l.texture.clone(), instances: n - 1..n, kind: Kind::Loose, casts: false, part: parts.next() });
            }
        }
        stats.cards = cap.cards.len();
        stats.loose = loose.len();
        // What is see-through, last: its depth (casting its shadow still), then itself over what it
        // hides (blended once).
        for g in &faded {
            groups.push(Group { mesh: g.mesh.clone(), texture: g.texture.clone(), instances: g.instances.clone(), kind: Kind::FadedDepth, casts: g.casts, part: g.part.clone() });
        }
        for g in faded {
            groups.push(Group { kind: Kind::Faded, casts: false, ..g });
        }
        // The hit flashes over the figures they belong to (their depth is there).
        for g in flashes {
            groups.push(g);
        }
        // The lit panes: into the marks.
        let mut pane_at: HashMap<usize, usize> = HashMap::new();
        let mut panes: Vec<(Texture2D, Vec<Instance>)> = Vec::new();
        for p in &cap.panes {
            let [bl, br, tl] = p.corners;
            let (u, up) = (br - bl, tl - bl);
            // (A hair inside the picture: nearest sampling on its edge could take the next one.)
            let r = p.uv;
            let uv = [r.x + r.w * 0.002, r.y + r.h * 0.002, r.x + r.w * 0.998, r.y + r.h * 0.998];
            let inst = Instance { model: [[u.x, u.y, u.z, 0.0], [up.x, up.y, up.z, 0.0], [0.0; 4], [bl.x, bl.y, bl.z, 1.0]], tint: [1.0, 1.0, 1.0, p.strength.clamp(0.0, 1.0)], extra: uv, ..Default::default() };
            match pane_at.get(&p.texture.key()) {
                Some(&i) => panes[i].1.push(inst),
                None => {
                    pane_at.insert(p.texture.key(), panes.len());
                    panes.push((p.texture.clone(), vec![inst]));
                }
            }
        }
        stats.panes = cap.panes.len();
        for (texture, list) in panes {
            let start = instances.len() as u32;
            instances.extend(list);
            groups.push(Group { mesh: st.card_quad.clone(), texture: Some(texture), instances: start..instances.len() as u32, kind: Kind::Pane, casts: false, part: None });
        }
        // What is outlined: into the mask, after everything; the part of the screen it covers.
        outline_rects.extend(seen.iter().filter(|s| cap.outlined.contains_key(&s.seq)).map(|s| s.rect));
        for o in outlines {
            instances.push(o.inst);
            let n = instances.len() as u32;
            groups.push(Group { mesh: o.mesh, texture: o.texture, instances: n - 1..n, kind: o.kind, casts: false, part: o.part });
        }
        let outline_rect = outline_rects.into_iter().reduce(|a, b| a.combine_with(b));
        // The light (the sun in steps of two minutes of the clock: the shadow map needn't be drawn
        // again every frame while the clock runs).
        let (sky_col, earth_col) = (vec3(0.52, 0.56, 0.66), vec3(0.34, 0.31, 0.28));
        // The lamps nearest the view's middle whose circles reach what is seen, in the light
        // pass's order.
        let (lamp_ambient, near) = match LAMPS_NOW.with(|n| n.borrow_mut().take()) {
            Some((ambient, list)) => {
                let mut near: Vec<(usize, Lamp)> = list.into_iter().enumerate().filter(|(_, l)| overlap(Rect::new(l.circle.x - l.radius, l.circle.y - l.radius, 2.0 * l.radius, 2.0 * l.radius), seen_ground)).collect();
                near.sort_by(|a, b| a.1.circle.distance_squared(v.target).total_cmp(&b.1.circle.distance_squared(v.target)));
                // (On a map without light of its own, how far the first lamp left out is: those listed nearly as far light
                // from their sides less. Any other light there is softens a lamp's sides toward its circle's rim by itself.)
                let black = ambient.r.max(ambient.g).max(ambient.b) < BLACK;
                let end = near.get(LAMPS).filter(|_| black).map(|(_, l)| l.circle.distance(v.target));
                near.truncate(LAMPS);
                near.sort_by_key(|(k, _)| *k);
                (ambient, near.into_iter().map(|(_, l)| Lamp { side: side_light(l.circle.distance(v.target), end), ..l }).collect::<Vec<_>>())
            }
            None => (WHITE, Vec::new()),
        };
        stats.lamps = near.len();
        let (sun_dir, strength, key, key_color) = sun(Sky { hour: (sky.hour * 30.0).round() / 30.0, ..sky });
        // (Down to the deepest chasm's floor: shadows fall into it.)
        let bottom = ground.as_ref().and_then(|g| g.chasm.as_ref()).map_or(0.0, |c| -c.deepest);
        let (light, depth_px) = light_matrix(sun_dir, region, bottom, 12.0 * 32.0);
        let shadows = opts.shadows && strength > 0.0;
        // Inside a building: the windows' patches nearest the view (as the shader knows them) and
        // the lights that cast, each drawing its part of the shadow map ([`indoor`]).
        let (in_patches, in_casters) = INDOOR_NOW.with(|n| n.borrow_mut().take()).unwrap_or_default();
        let mut shown: Vec<usize> = (0..in_patches.len()).filter(|&k| overlap(in_patches[k].bounds(), seen_ground)).collect();
        shown.sort_by(|&a, &b| in_patches[a].center().distance_squared(v.target).total_cmp(&in_patches[b].center().distance_squared(v.target)));
        shown.truncate(PATCHES);
        let mut casters: Vec<CasterView> = if opts.shadows && !shadows {
            in_casters.iter().filter_map(|c| caster_view(c, &near, &shown, opts.shadow_size, sky.softness)).take(super::interior::CASTERS).collect()
        } else {
            Vec::new()
        };
        // (Side by side in the map's top half, a square each.)
        for (k, c) in casters.iter_mut().enumerate() {
            c.3[0] = k as f32 * 0.5;
        }
        let lit_inside = !casters.is_empty();
        stats.casters = casters.len();
        // The shadow map is drawn again when what casts or the sun changed; when only figures'
        // bones did (standing and breathing), every few frames.
        let redraw = (shadows || lit_inside) && {
            let mut still = Fnv::new();
            still.floats(&light.to_cols_array());
            for c in &casters {
                still.floats(&c.0.to_cols_array());
            }
            still.words(&[opts.shadow_size as u64, assets.generation]);
            for g in groups.iter().filter(|g| g.casts) {
                let part = g.part.clone().unwrap_or(0..u32::MAX);
                still.words(&[Rc::as_ptr(&g.mesh) as usize as u64, g.texture.as_ref().map_or(0, |t| t.key() as u64), g.kind as u64, part.start as u64, part.end as u64]);
                for i in &instances[g.instances.start as usize..g.instances.end as usize] {
                    for c in &i.model {
                        still.floats(c);
                    }
                    still.floats(&i.tint);
                    still.floats(&i.extra);
                    still.floats(&i.skin);
                }
            }
            let mut moving = Fnv::new();
            for b in &bones {
                moving.floats(b);
            }
            let (still, moving) = (still.0, moving.0);
            let again = match st.shadow_keys {
                Some((s, m)) => s != still || (m != moving && st.frames >= st.shadow_frame + BONES_EVERY),
                None => true,
            };
            if again {
                st.shadow_keys = Some((still, moving));
                st.shadow_frame = st.frames;
            }
            again
        };
        if !(shadows || lit_inside) {
            st.shadow_keys = None;
        }
        // The water: seen this frame, mirrored with the player's reflections; the lamps' streaks
        // on it glow after the light map.
        let water_seen = water.as_ref().is_some_and(|w| w.shown([vec2(0.0, 0.0), vec2(v.screen.x, 0.0), v.screen, vec2(0.0, v.screen.y)].map(|s| v.to_world(s))));
        stats.water = water_seen;
        let mirrored = water_seen && opts.reflections;
        if water_seen && !near.is_empty() {
            for (texture, k) in &chunk_draws {
                groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: *k..*k + 1, kind: Kind::Glow, casts: false, part: None });
            }
        }
        // (The map's size on a map with chasms: what lies below the ground is not seen past its edge.)
        let chasm_map = ground.as_ref().and_then(|g| g.chasm.as_ref()).map_or(Vec2::ZERO, |c| c.size);
        let water_rows = |pass| super::water::globals(pass, sky.hour, sky.outdoor, sky.rain, if sky.indoors { crate::map::Wind::CALM } else { sky.wind }, water.as_deref());
        let mut globals = Globals {
            view_proj: vp.to_cols_array(),
            light: light.to_cols_array(),
            // (w: how strong the shadows are, on the models' key light.)
            key: [key.x, key.y, key.z, strength],
            sun: [sun_dir.x, sun_dir.y, sun_dir.z, shadows as u8 as f32],
            // Ground shadow's darkness, a card's in shadow, the depth bias, a shadow-map texel.
            shade: [GROUND_SHADE * strength, 0.45 * strength, 1.5 * depth_px, sky.softness.clamp(0.0, 4.0) / opts.shadow_size as f32],
            sky: [sky_col.x, sky_col.y, sky_col.z, 0.0],
            earth: [earth_col.x, earth_col.y, earth_col.z, chasm_map.x],
            key_color: [key_color.x, key_color.y, key_color.z, chasm_map.y],
            camera: [back.x, back.y, back.z, 0.0],
            time: {
                let (tw, th) = ((screen_width().round().max(1.0) as u32 * opts.smoothing.factor()) as f32, (screen_height().round().max(1.0) as u32 * opts.smoothing.factor()) as f32);
                [shader_time(), 1.0 / tw, 1.0 / th, 0.0]
            },
            ambient: [lamp_ambient.r, lamp_ambient.g, lamp_ambient.b, near.len() as f32],
            to_ground: {
                // (A pixel of the picture is 1 / factor of the screen's.)
                let f = opts.smoothing.factor() as f32;
                let o = v.to_world(Vec2::ZERO);
                let (ax, ay) = (v.to_world(vec2(1.0 / f, 0.0)) - o, v.to_world(vec2(0.0, 1.0 / f)) - o);
                [[o.x, o.y, ax.x, ax.y], [ay.x, ay.y, 0.0, 0.0]]
            },
            lamps: {
                let mut rows = [[0.0; 4]; 3 * LAMPS];
                for (k, l) in near.iter().enumerate() {
                    rows[3 * k] = [l.under.x, l.under.y, l.radius, l.height];
                    rows[3 * k + 1] = [l.color.x, l.color.y, l.color.z, l.strength];
                    rows[3 * k + 2] = [l.circle.x, l.circle.y, l.side, 0.0];
                }
                rows
            },
            water: water_rows(super::water::Pass::Plain),
            indoor: [shown.len() as f32, casters.len() as f32, 0.0, 0.0],
            patches: {
                let mut rows = [[0.0; 4]; 3 * PATCHES];
                for (j, &k) in shown.iter().enumerate() {
                    let p = &in_patches[k];
                    rows[3 * j] = [p.origin.x, p.origin.y, p.u.x, p.u.y];
                    rows[3 * j + 1] = [p.v.x, p.v.y, p.soft, 0.0];
                    rows[3 * j + 2] = [p.color.x, p.color.y, p.color.z, p.strength.clamp(0.0, 1.0)];
                }
                rows
            },
            casters: {
                let mut rows = [[0.0; 4]; 6 * super::interior::CASTERS];
                for (k, (m, _, which, info)) in casters.iter().enumerate() {
                    let c = m.to_cols_array_2d();
                    rows[6 * k..6 * k + 4].copy_from_slice(&c);
                    rows[6 * k + 4] = *info;
                    rows[6 * k + 5] = [which[0], which[1], 0.0, 0.0];
                }
                rows
            },
        };
        let draws: Vec<SceneDraw> = groups.iter().map(|g| SceneDraw { mesh: &g.mesh, texture: g.texture.as_ref(), instances: g.instances.clone(), kind: g.kind, casts: g.casts && (shadows || lit_inside), part: g.part.clone() }).collect();
        stats.draws = draws.len();
        stats.mesh_mb = (st.meshes.values().flatten().map(|e| e.mesh.bytes()).sum::<u64>() + st.figure_meshes.values().flatten().map(|(m, _)| m.bytes()).sum::<u64>()) as f64 / (1024.0 * 1024.0);
        let (w, h) = (screen_width().round().max(1.0) as u32, screen_height().round().max(1.0) as u32);
        // What stands drawn mirrored through the water's plane, half the screen's size, without
        // lamps and shadows (what is under the water left out: `mirror_cut`), for the water to read.
        if mirrored && !gfx::unseen() {
            let _t = crate::perf::span("water_mirror");
            if st.mirror.is_none() {
                st.mirror = Scene::new(SHADER).map_err(|e| crate::say!(Scene, "the water's reflections: {e}")).ok();
            }
            let (mw, mh) = ((w / 2).max(1), (h / 2).max(1));
            let mut mg = globals.clone();
            mg.view_proj = (vp * Mat4::from_scale(vec3(1.0, -1.0, 1.0))).to_cols_array();
            mg.camera = [back.x, -back.y, back.z, 0.0];
            mg.time = [mg.time[0], 1.0 / mw as f32, 1.0 / mh as f32, 0.0];
            mg.ambient[3] = 0.0;
            mg.sun[3] = 0.0;
            mg.indoor = [0.0; 4];
            mg.water = water_rows(super::water::Pass::Mirror);
            let mdraws: Vec<SceneDraw> = draws.iter().filter(|d| matches!(d.kind, Kind::Solid | Kind::Card | Kind::FadedDepth | Kind::Faded)).map(|d| SceneDraw { mesh: d.mesh, texture: d.texture, instances: d.instances.clone(), kind: d.kind, casts: false, part: d.part.clone() }).collect();
            let spot = (gfx::scene::made_on_the_spot(), crate::sys::now_secs());
            let picture = st.mirror.as_mut().map(|m| {
                let refs: Vec<&Texture2D> = extras.iter().collect();
                let frame = SceneFrame { width: mw, height: mh, smoothing: Smoothing::None, shadow_size: 0, shadow_redraw: false, shadow_views: &[], globals: &mg.bytes(), instances: &instances, bones: &bones, draws: &mdraws, extras: &refs };
                m.draw(&frame).picture
            });
            on_the_spot("mirror", spot);
            if let Some(p) = picture {
                extras[5] = p;
                globals.water = water_rows(super::water::Pass::Mirrored);
                stats.mirrored = true;
            }
        }
        let extra_refs: Vec<&Texture2D> = extras.iter().collect();
        // Inside, each caster's part of the shadow map, drawn with its own camera.
        let view_bytes: Vec<Vec<u8>> = casters
            .iter()
            .map(|(m, sun_row, ..)| {
                let mut vg = globals.clone();
                vg.light = m.to_cols_array();
                vg.sun = *sun_row;
                vg.bytes()
            })
            .collect();
        let half = opts.shadow_size as f32 / 2.0;
        let views: Vec<gfx::scene::ShadowView> = view_bytes.iter().enumerate().map(|(k, b)| gfx::scene::ShadowView { globals: b, viewport: [k as f32 * half, 0.0, half, half] }).collect();
        let frame = SceneFrame { width: w, height: h, smoothing: opts.smoothing, shadow_size: if shadows || lit_inside { opts.shadow_size } else { 0 }, shadow_redraw: redraw, shadow_views: &views, globals: &globals.bytes(), instances: &instances, bones: &bones, draws: &draws, extras: &extra_refs };
        let spot = (gfx::scene::made_on_the_spot(), crate::sys::now_secs());
        // (A frame nobody sees, `gfx::set_unseen`: everything counted and collected as ever, no work for the card; the
        // outline's shape stands for itself, the shadow map is drawn again in the next frame seen.)
        let pictures = if gfx::unseen() {
            st.shadow_keys = None;
            let outline = draws.iter().any(|d| d.kind.outlines()).then(|| st.nothing.clone());
            gfx::scene::ScenePictures { picture: st.nothing.clone(), marks: None, glow: None, outline, shadow_drawn: false }
        } else {
            st.scene.draw(&frame)
        };
        on_the_spot("main", spot);
        stats.shadow_drawn = pictures.shadow_drawn;
        st.shadow_draws += pictures.shadow_drawn as u64;
        drop(draws);
        drop(groups);
        stats.target_mb = st.scene.bytes() as f64 / (1024.0 * 1024.0);
        set_default_camera();
        let whole = DrawTextureParams { dest_size: Some(vec2(screen_width(), screen_height())), ..Default::default() };
        gl_use_material(&st.composite);
        if let Some(f) = &flats_on_screen {
            draw_texture_ex(&f.texture, 0.0, 0.0, WHITE, whole.clone());
        }
        draw_texture_ex(&pictures.picture, 0.0, 0.0, WHITE, whole.clone());
        // The panes' marks: the screen's alpha `1 - strength` where a lit pane shows.
        if let (Some(marks), Some(mark)) = (&pictures.marks, super::lighting::pane_mark()) {
            gl_use_material(&mark);
            draw_texture_ex(marks, 0.0, 0.0, WHITE, whole);
        }
        gl_use_default_material();
        st.picture = Some(pictures.picture);
        st.marks = pictures.marks;
        st.glow = pictures.glow;
        st.outline = match (pictures.outline, outline_rect) {
            (Some(mask), Some(rect)) => Some((mask, rect, cap.colours.clone())),
            _ => None,
        };
        st.outlined = None;
        st.last = stats;
        st.frames += 1;
        if st.frames % 600 == 1 {
            let o = opts;
            // (shadow_draws: the frames that drew the shadow map since the last line, of how many.)
            crate::perf::say(&format!(
                "scene3d solids={} models={} blocks={} cards={} loose={} faded={} panes={} lamps={} figures={} bones={} chunks={} chasm_vertices={} draws={} triangles={} mesh_mb={:.1} target_mb={:.1} smoothing={:?} shadows={} shadow_size={} shadow_draws={}/{} poses={}",
                stats.solids, stats.models, stats.blocks, stats.cards, stats.loose, stats.faded, stats.panes, stats.lamps, stats.figures, stats.bones, stats.chunks, stats.chasm_vertices, stats.draws, stats.triangles, stats.mesh_mb, stats.target_mb, o.smoothing, shadows, o.shadow_size, st.shadow_draws, st.frames - st.shadow_since, assets.models.poses_report()
            ));
            st.shadow_draws = 0;
            st.shadow_since = st.frames;
        }
        Some(stats)
    })
}

/// What [`caster_view`] gives a caster: its matrix, its sun for the shadow pass, which light it is to the shader, where and how to look.
type CasterView = (Mat4, [f32; 4], [f32; 2], [f32; 4]);

/// The camera of light caster `c` inside a building ([`indoor`]) for its part of a shadow map
/// `size` texels a side (a square of half its side), with the frame's lamps `near` and the
/// patches the shader has (`shown`: their numbers among those given): its matrix (wgpu's clip
/// space), what the shadow pass reads as its sun (a lamp: where it shines from, w 2; a window: the
/// sun's direction, w 1), which light it is to the shader (1 a lamp, 2 a patch; its number) and
/// its row of where and how to look (left filled in by the caller; width, a texel, the depth's
/// bias). None when its light isn't among them.
fn caster_view(c: &super::interior::Caster, near: &[Lamp], shown: &[usize], size: u32, softness: f32) -> Option<CasterView> {
    let texel = softness.clamp(0.0, 4.0).max(0.5) / size.max(1) as f32;
    match *c {
        super::interior::Caster::Lamp { under, height, radius } => {
            let k = near.iter().position(|l| l.under.distance(under) < 0.5 && (l.height - height).abs() < 0.5)?;
            // Looking straight down from the lamp over its reach on the floor: the floor is square
            // to the camera, so its texels are even.
            let eye = vec3(under.x, height, under.y);
            let (near_z, far_z) = (1.0, height * 1.25 + 16.0);
            let fov = (2.0 * (radius / height.max(1.0)).atan()).clamp(0.2, 3.05);
            let m = glam::camera::rh::proj::directx::perspective(fov, 1.0, near_z, far_z) * glam::camera::rh::view::look_at_mat4(eye, eye - Vec3::Y, -Vec3::Z);
            // (The depth a pixel and a half deep at the floor.)
            let bias = 1.5 * far_z * near_z / ((far_z - near_z) * height * height).max(1e-3);
            Some((m, [under.x, height, under.y, 2.0], [1.0, k as f32], [0.0, 0.5, texel, bias]))
        }
        super::interior::Caster::Window { patch, sun, region, top } => {
            let j = shown.iter().position(|&k| k == patch)?;
            let (m, depth_px) = light_matrix(sun, region, 0.0, top);
            Some((m, [sun.x, sun.y, sun.z, 1.0], [2.0, j as f32], [0.0, 0.5, texel, 1.5 * depth_px]))
        }
    }
}

/// A bone into the frame's bones: its matrix's first three rows.
pub(super) fn push_bone(out: &mut Vec<[f32; 4]>, m: &Mat4) {
    let c = m.to_cols_array_2d();
    for r in 0..3 {
        out.push([c[0][r], c[1][r], c[2][r], c[3][r]]);
    }
}

/// The direction on the ground the screen shows going along `s` (pixels, y down), for a camera
/// with `right` and `up` (a step `g` on the ground goes `g · right` across and `-g · up` down).
fn ground_dir(right: Vec3, up: Vec3, s: Vec2) -> Vec3 {
    let (a, b, c, d) = (right.x, right.z, -up.x, -up.z);
    let det = a * d - b * c;
    if det.abs() < 1e-6 {
        return Vec3::X;
    }
    vec3((s.x * d - b * s.y) / det, 0.0, (a * s.y - c * s.x) / det).normalize_or(Vec3::X)
}

/// How far a standing figure is lifted (world pixels) so that nothing of it is under the ground:
/// its pose's lowest point `lo_y` (the pose's units, `scale` world pixels each). A clip that ends
/// below its origin (the flyers' fall) hid its corpse under the ground, where its picture had
/// been drawn over it. A walking foot's dip under the ground (less than [`DIP`]) is left: a figure
/// would bob with its steps.
fn out_of_ground(lo_y: f32, scale: f32) -> f32 {
    (-lo_y * scale - DIP).max(0.0)
}

/// How deep (world pixels) a standing figure may reach under the ground ([`out_of_ground`]).
const DIP: f32 = 2.0;

/// A figure drawn last frame (the anchor it was drawn at, its box's corners, lying: drawn on its
/// back): [`drawn_figure`].
pub(super) type DrawnFigure = (Vec2, [Vec3; 8], bool);

thread_local! {
    pub(super) static DRAWN: RefCell<Vec<DrawnFigure>> = const { RefCell::new(Vec::new()) };
}

/// The figure drawn at ground point `anchor` in the last frame: the box round its pose (world
/// pixels, y up; with all drawn there, a mount's rider too) and whether it was laid on its back
/// (in a bed, a body without a `die` clip). None when nothing was drawn there.
pub fn drawn_figure(anchor: Vec2) -> Option<((Vec3, Vec3), bool)> {
    DRAWN.with(|d| {
        d.borrow().iter().filter(|(a, ..)| a.distance_squared(anchor) < 0.25).fold(None, |acc: Option<((Vec3, Vec3), bool)>, (_, c, lying)| {
            let (lo, hi) = c.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            Some(match acc {
                Some(((l, h), y)) => ((l.min(lo), h.max(hi)), y || *lying),
                None => ((lo, hi), *lying),
            })
        })
    })
}

/// What [`figures`] gives the frame: the bones' rows, the hit flashes' groups (drawn last) and
/// each figure's box (its corners, its number in the depth order) for the flat things' depth.
struct Figures {
    bones: Vec<[f32; 4]>,
    flashes: Vec<Group>,
    boxes: Vec<([Vec3; 8], u32)>,
    /// The outlined figures' meshes ([`outline`]).
    outlines: Vec<OutlineDraw>,
}

/// A thing outlined ([`outline`]): its mesh and texture drawn again into the outline's mask, the
/// instance tinted with its channel ([`channel`]).
struct OutlineDraw {
    mesh: Rc<SceneMesh>,
    texture: Option<Texture2D>,
    inst: Instance,
    part: Option<std::ops::Range<u32>>,
    kind: Kind,
}

/// The tint that marks channel `k` of the outline's mask.
fn channel(k: usize) -> [f32; 4] {
    let mut c = [0.0, 0.0, 0.0, 1.0];
    c[k.min(2)] = 1.0;
    c
}

/// Figures' instances of one mesh and texture drawn one way (0 solid, 1 see-through, 2 the hit
/// flash).
type FigureList = (Rc<SceneMesh>, Option<Texture2D>, u8, Vec<Instance>);

/// How finely the cloth of each of `cap`'s figures is moved ([`moving::care_for`]), by where it is on the screen.
fn cares(cap: &Capture, v: iso::View) -> Vec<cloth::Care> {
    let middle = v.screen / 2.0;
    let mut owners = Vec::new();
    let seen: Vec<(bool, f32, f32, bool)> = cap
        .figures
        .iter()
        .map(|f| {
            // (Only who wears a sheet counts, once: the hit flash is the same figure again.)
            let worn = f.owner.is_some() && f.live.parts.iter().any(|p| p.cloth.is_some()) && !f.flash;
            let h = f.live.stand * f.live.scale * f.size * v.upright_scale();
            let room = Rect::new(-h, -h * 0.5, v.screen.x + 2.0 * h, v.screen.y + 2.0 * h);
            let first = worn && !owners.contains(&f.owner);
            owners.push(f.owner);
            (room.contains(f.feet), if first { h } else { 0.0 }, f.feet.distance(middle), f.owner == Some(u64::MAX))
        })
        .collect();
    let mut out = moving::care_for(&seen);
    for i in 1..out.len() {
        if let Some(first) = owners[..i].iter().position(|o| o.is_some() && *o == owners[i]) {
            out[i] = out[first];
        }
    }
    out
}

/// The figures of `cap` into the frame: a group per mesh, look and how it is drawn (solid ones
/// into `groups`, see-through ones into `faded`, with their instances), and what else the frame
/// needs of them ([`Figures`]).
#[allow(clippy::too_many_arguments)]
fn figures(st: &mut State, assets: &super::Assets, cap: &Capture, v: iso::View, (right, up): (Vec3, Vec3), k: f32, wind: crate::map::Wind, instances: &mut Vec<Instance>, groups: &mut Vec<Group>, faded: &mut Vec<Group>, stats: &mut Stats) -> Figures {
    let us = v.upright_scale();
    // (As the cards: a screen point in the upright plane through the anchor.)
    let place = |anchor: Vec2, s: Vec2| {
        let sa = v.to_screen(anchor);
        vec3(anchor.x, 0.0, anchor.y) + right * ((s.x - sa.x) / us) + Vec3::Y * ((sa.y - s.y) / k)
    };
    // The pose's space is turned against the world as the pictures were seen ([`model::ISO_TURN`]).
    let unturn = Mat4::from_rotation_y(-model::ISO_TURN);
    let mut bones = Vec::new();
    let mut boxes = Vec::new();
    let mut drawn = Vec::new();
    let mut outlines = Vec::new();
    // By mesh, texture and how it is drawn (0 solid, 1 see-through, 2 the hit flash).
    let mut lists: Vec<FigureList> = Vec::new();
    let mut at: HashMap<(model::FigureMesh, usize, u8), usize> = HashMap::new();
    // (Cloth that sways: each owner's chains stepped on to this frame; those not drawn for a while forgotten.)
    let now = gfx::time::shader_time();
    super::sway::forget_old(now);
    moving::begin(now);
    let mut cares = cares(cap, v).into_iter();
    for f in &cap.figures {
        let care = cares.next().unwrap_or(cloth::Care::Light);
        let l = &f.live;
        let mirror = if f.flip { Mat4::from_cols(Vec4::Z, Vec4::Y, Vec4::X, Vec4::W) } else { Mat4::IDENTITY };
        let body = mirror * Mat4::from_scale(Vec3::splat(l.scale * f.size)) * unturn;
        let corners = |m: Mat4| Bounds { lo: l.lo, hi: l.hi, scale: 1.0, yaw: 0.0 }.corners(m);
        // (On something walked on: the ground it stands on is that high.)
        let lift = cap.lift_of(f.seq);
        let (m, cut) = match f.lay {
            Lay::Stand => (Mat4::from_translation(place(f.anchor, f.feet) + Vec3::Y * (lift + out_of_ground(l.lo.y, l.scale * f.size))) * body, 0.0),
            Lay::Cut(y) => (Mat4::from_translation(place(f.anchor, f.feet) + Vec3::Y * lift) * body, (place(f.anchor, vec2(f.feet.x, y)).y + lift).max(lift)),
            Lay::Lie { center, angle } => {
                // On its back, its front to the sky, its head along the ground where the
                // picture's top would point.
                let d = ground_dir(right, up, vec2(angle.sin(), -angle.cos()));
                let lie = Mat4::from_cols(d.cross(Vec3::Y).extend(0.0), d.extend(0.0), Vec4::Y, Vec4::W) * body;
                let (lo, hi) = corners(lie).iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                // Its middle where the picture's would be, no part of it under the ground.
                let c = place(f.anchor, center) + Vec3::Y * lift;
                let mid = (lo + hi) / 2.0;
                let y = c.y.max(lift + (hi.y - lo.y) / 2.0);
                (Mat4::from_translation(vec3(c.x - mid.x, y - mid.y, c.z - mid.z)) * lie, 0.0)
            }
        };
        let class = if f.flash {
            2
        } else if see_through(f.tint) {
            1
        } else {
            0
        };
        if class != 2 {
            boxes.push((corners(m), f.seq));
            drawn.push((f.anchor, corners(m), matches!(f.lay, Lay::Lie { .. })));
            stats.figures += 1;
        }
        // (Between its poses, its cloth moved on; the hit flash over it is asked for in the same frame: as it is drawn.)
        let next = f.next.as_ref().map(|(n, t)| (&**n, *t));
        let moved = match f.owner {
            Some(owner) => {
                let gust = moving::gust(wind, now, owner);
                moving::figure(owner, l, next, f.once, &moving::Place { m, ground: lift, wind: gust }, care, now)
            }
            None => moving::at_rest(l, next),
        };
        for (p, own) in l.parts.iter().zip(&moved) {
            let Some((mesh, triangles)) = st.figure_mesh(&assets.models, &p.mesh) else { continue };
            let base = (bones.len() / 3) as f32;
            for b in own {
                push_bone(&mut bones, b);
            }
            stats.triangles += triangles;
            let inst = Instance { model: cols(m), tint: rgba(f.tint), extra: [l.near as u8 as f32, 0.0, 0.0, 0.0], skin: [base, cut, (class == 2) as u8 as f32, 0.0] };
            if let Some(&ch) = cap.outlined.get(&f.seq).filter(|_| class != 2) {
                outlines.push(OutlineDraw { mesh: mesh.clone(), texture: p.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::Outline });
            }
            let key = (p.mesh.clone(), p.texture.as_ref().map_or(0, Texture2D::key), class);
            match at.get(&key) {
                Some(&i) => lists[i].3.push(inst),
                None => {
                    at.insert(key, lists.len());
                    lists.push((mesh, p.texture.clone(), class, vec![inst]));
                }
            }
        }
    }
    stats.bones = bones.len() / 3;
    DRAWN.with(|d| *d.borrow_mut() = drawn);
    let mut flashes = Vec::new();
    for (mesh, texture, class, list) in lists {
        let start = instances.len() as u32;
        instances.extend(list);
        // (A faded figure's depth casts its shadow: `casts` in the list of what is see-through.)
        let g = Group { mesh, texture, instances: start..instances.len() as u32, kind: if class == 2 { Kind::Faded } else { Kind::Solid }, casts: class != 2, part: None };
        match class {
            0 => groups.push(g),
            1 => faded.push(g),
            _ => flashes.push(g),
        }
    }
    Figures { bones, flashes, boxes, outlines }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a wall (a block) with an upright card standing behind it and one beside it, through
    /// the scene's whole pass: the picture isn't empty, the card beside shows, the one behind is
    /// hidden by the wall (the depth buffer), and each lands where its picture would. Skipped
    /// without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_wall_hides_a_card_behind_it() {
        let (w, h) = (320u32, 240u32);
        let done = std::thread::spawn(move || {
            if let Err(e) = gfx::init_headless(w, h) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            gfx::begin_frame();
            let v = iso::View { target: vec2(176.0, 176.0), scale: 1.0, screen: vec2(w as f32, h as f32) };
            let green = Texture2D::from_rgba8(4, 4, &[[40u8, 220, 60, 255]; 16].concat());
            begin(v, &[]);
            // The wall: two tiles long west to east, 48 high, south of the first card.
            let wall = Rect::new(112.0, 176.0, 64.0, 12.0);
            set_anchor(vec2(144.0, 188.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), wall, 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
            // Two figures 40 high: behind the wall, and two tiles east of it in the open.
            let stand = |feet: Vec2| {
                set_camera(&v.upright(feet));
                set_anchor(feet);
                card(&green, Rect::new(0.0, 0.0, 4.0, 4.0), Rect::new(feet.x - 8.0, feet.y - 40.0, 16.0, 40.0), false, WHITE, false);
            };
            let (behind, open) = (vec2(144.0, 164.0), vec2(240.0, 150.0));
            stand(behind);
            stand(open);
            let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            assert_eq!((stats.blocks, stats.cards), (1, 2));
            let img = last_picture().expect("a picture").get_texture_data();
            let (pw, ph) = (img.width as f32 / w as f32, img.height as f32 / h as f32);
            let px = |s: Vec2| {
                let (x, y) = ((s.x * pw) as usize, (s.y * ph) as usize);
                let k = (y * img.width as usize + x) * 4;
                [img.bytes[k], img.bytes[k + 1], img.bytes[k + 2], img.bytes[k + 3]].map(i32::from)
            };
            let drawn = img.bytes.chunks(4).filter(|p| p[3] > 0).count();
            assert!(drawn > 500, "the picture is (nearly) empty: {drawn} pixels");
            // A figure's middle: 20 above its feet, upright pixels.
            let middle = |feet: Vec2| v.to_screen(feet) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale());
            let (a, b) = (px(middle(open)), px(middle(behind)));
            assert!(a[3] > 200 && a[1] > a[0] + 60, "the figure in the open isn't seen where its picture would be: {a:?}");
            assert!(b[3] > 200 && b[0] > b[1] + 30, "the figure behind the wall shows through it: {b:?}");
            // Beside the figure in the open: nothing.
            let side = px(v.to_screen(open) + vec2(40.0, -20.0));
            assert!(side[3] < 10, "the card reaches beyond its picture: {side:?}");
            gfx::end_frame();
        });
        done.join().unwrap();
    }

    /// A pose that sinks under its origin (the flyers' Die ends below it) is lifted until its
    /// lowest point is no deeper than a walking foot's dip; one on or above the ground (standing,
    /// hovering) or dipping a foot (the hero's walk: 0.03 units of 23.5 pixels) is not.
    #[test]
    fn nothing_of_a_figure_is_under_the_ground() {
        assert!((out_of_ground(-14.7, 0.71) - (14.7 * 0.71 - DIP)).abs() < 1e-4);
        assert_eq!(out_of_ground(-0.03, 23.5), 0.0);
        assert_eq!(out_of_ground(0.0, 23.5), 0.0);
        assert_eq!(out_of_ground(3.0, 0.5), 0.0);
    }
}

#[cfg(test)]
mod side_tests {
    use super::*;

    /// All of a lamp's side light while every lamp fits the list; none for one as far as the first left out, so the two change places unseen.
    #[test]
    fn a_lamps_side_light_fades_at_the_lists_end() {
        assert_eq!(side_light(900.0, None), 1.0);
        assert_eq!((side_light(100.0, Some(400.0)), side_light(400.0, Some(400.0))), (1.0, 0.0));
        assert!((side_light(352.0, Some(400.0)) - 0.5).abs() < 1e-6);
    }
}
