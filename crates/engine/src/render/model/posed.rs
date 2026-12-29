//! Posing a model: its bones, the pieces it wears, what it holds and carries put together ([`posed`]) and
//! laid out as it is seen ([`Shot`]); the live poses and pictures kept ([`Models::pose`]).

use super::*;

/// Where a hand holds things when its model doesn't say ([`ModelDef::grip`]): past the wrist along
/// the forearm, toward the palm, in parts of the standing height.
pub(super) const DEFAULT_GRIP: [f32; 2] = [0.07 / 1.7, 0.0];

/// A grip axis that doesn't run back into the forearm (`along` = wrist from the elbow): a
/// clip's fist turned over in a thrust would otherwise point a spear at the wearer's elbow.
fn out_of_fist(axis: Vec3, along: Vec3) -> Vec3 {
    if axis.dot(along) < -0.5 {
        -axis
    } else {
        axis
    }
}

/// A hand bone and the local axes of its thumb side (the grip axis) and of its palm (the side
/// that faces the body at rest: where a closed fist's hole is, [`ModelDef::grip`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct HandBone {
    pub(super) node: usize,
    pub(super) parent: Option<usize>,
    pub(super) thumb: Vec3,
    pub(super) palm: Vec3,
}

/// Which ways the width and the depth of a bone go ([`crate::defs::BoneScale`]), where it lies at rest: the model's space, each way one long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneAcross {
    /// Its node and its place among the model's joints.
    pub node: usize,
    pub joint: usize,
    /// The joint, which stays where it is, and the way from there to the next one (`Vec3::ZERO` for a bone without a next one).
    pub at: Vec3,
    pub to_next: Vec3,
    /// Sideways, or up and down for a bone that runs sideways.
    pub width: Vec3,
    /// Front to back.
    pub depth: Vec3,
}

/// [`BoneAcross`] of the bone named `bone` (upper or lower case alike); None when `model` has no such joint.
pub fn bone_across(model: &Model, bone: &str) -> Option<BoneAcross> {
    let node = model.nodes.iter().position(|x| x.name.eq_ignore_ascii_case(bone))?;
    let joint = model.joints.iter().position(|&j| j == node)?;
    let bind = model.inverse_bind[joint].inverse();
    let at = bind.w_axis.truncate();
    // Along the bone: to its first child joint, else its own Y axis.
    let child = model.joints.iter().enumerate().find(|(_, &j)| model.nodes[j].parent == Some(node)).map(|(kc, _)| model.inverse_bind[kc].inverse().w_axis.truncate() - at).filter(|c| c.length() > 1e-6);
    let d = child.unwrap_or_else(|| bind.y_axis.truncate()).normalize_or(Vec3::Y);
    let across = |a: Vec3| a - d * a.dot(d);
    let width = if across(Vec3::X).length() > 0.3 { across(Vec3::X) } else { across(Vec3::Y) }.normalize_or_zero();
    Some(BoneAcross { node, joint, at, to_next: child.unwrap_or_default(), width, depth: d.cross(width).normalize_or_zero() })
}

/// The skinning matrices of `def`'s bone scales on `model`: for each scaled bone (by name, upper
/// or lower case alike) the scale about its joint in the bind pose, across the bone ([`bone_across`]), as a matrix in
/// the bone's own space: `world * it * inverse_bind` = `world * inverse_bind * scale`.
pub(super) fn shape_of(def: &ModelDef, model: &Model) -> Vec<(usize, Mat4)> {
    let mut out = Vec::new();
    for b in &def.bone_scales {
        let Some(a) = bone_across(model, &b.bone) else { continue };
        let ib = model.inverse_bind[a.joint];
        let outer = |v: Vec3| Mat3::from_cols(v * v.x, v * v.y, v * v.z);
        let s3 = Mat3::IDENTITY + outer(a.width) * (b.width.clamp(0.1, 10.0) - 1.0) + outer(a.depth) * (b.depth.clamp(0.1, 10.0) - 1.0);
        let scale = Mat4::from_translation(a.at) * Mat4::from_mat3(s3) * Mat4::from_translation(-a.at);
        out.push((a.node, ib * scale * ib.inverse()));
    }
    out
}

/// The bones a backpack and a weapon put away hang on, by the names they are looked for (parts of them, the first found).
const BACK: [&str; 7] = ["spine02", "spine2", "upperchest", "chest", "spine01", "spine1", "spine"];
const HIPS: [&str; 3] = ["hips", "pelvis", "hip"];

/// The bones of a model the game found by their names for what hangs on them ([`Models::bones_used`]); None: it has none such.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BonesUsed {
    pub right_hand: Option<String>,
    pub left_hand: Option<String>,
    /// A backpack's, and a two-handed weapon's slung across it.
    pub back: Option<String>,
    /// A one-handed weapon's put away.
    pub hips: Option<String>,
    /// What a portrait looks at.
    pub head: Option<String>,
}

/// The upper back of a model: the spine bone nearest the shoulders and, in its own space, the
/// point on the back's skin behind it, up along the spine and out of the back.
#[derive(Clone, Copy, Debug)]
pub(super) struct BackBone {
    node: usize,
    at: Vec3,
    up: Vec3,
    out: Vec3,
}

/// [`BackBone`] of a model at rest (it faces +Z, so its back is the skin furthest toward -Z
/// around the bone's height and the body's middle).
pub(super) fn back_bone(model: &Model, rest: &[Mat4]) -> Option<BackBone> {
    let node = BACK.iter().find_map(|n| model.node(n))?;
    let m = rest[node];
    let at = m.w_axis.truncate();
    let (lo, hi) = model.bounds();
    let h = (hi.y - lo.y).max(1e-3);
    let mut skin = Vec::new();
    model.skin(rest, &mut skin);
    let near = skin.iter().map(|p| p.0).filter(|p| (p.y - at.y).abs() < h * 0.08 && (p.x - at.x).abs() < h * 0.08);
    let z = near.map(|p| p.z).fold(f32::MAX, f32::min);
    let z = if z == f32::MAX { at.z - h * 0.08 } else { z };
    let inv = m.inverse();
    Some(BackBone { node, at: inv.transform_point3(vec3(at.x, at.y, z)), up: inv.transform_vector3(Vec3::Y).normalize_or_zero(), out: inv.transform_vector3(-Vec3::Z).normalize_or_zero() })
}

/// The left hip of a model: its hip bone and, in its own space, the point at the side of the
/// body (the belt) where a sheathed weapon's handle sits, down, forward and outward.
#[derive(Clone, Copy, Debug)]
pub(super) struct HipBone {
    node: usize,
    at: Vec3,
    down: Vec3,
    fwd: Vec3,
    out: Vec3,
}

/// [`HipBone`] of a model at rest (facing +Z: its left is +X): the outside of the left thigh
/// (`right`: of the right one, mirrored) around the hip bone's height (not the widest skin
/// there: the hands hang beside the hips).
pub(super) fn hip_bone(model: &Model, rest: &[Mat4], right: bool) -> Option<HipBone> {
    let node = HIPS.iter().find_map(|n| model.node(n))?;
    let m = rest[node];
    let at = m.w_axis.truncate();
    let (lo, hi) = model.bounds();
    let h = (hi.y - lo.y).max(1e-3);
    // (Worked out on the left, +X; the right side is the same with x turned round.)
    let s = if right { -1.0 } else { 1.0 };
    let names: [&str; 5] = if right { ["rightupleg", "rightthigh", "thigh_r", "upperleg_r", "rightleg"] } else { ["leftupleg", "leftthigh", "thigh_l", "upperleg_l", "leftleg"] };
    // The thigh's top, else a guess beside the hip bone.
    let thigh = names
        .iter()
        .find_map(|n| model.node(n))
        .map(|n| s * rest[n].w_axis.x)
        .filter(|x| *x > s * at.x)
        .unwrap_or(s * at.x + h * 0.05);
    let mut skin = Vec::new();
    model.skin(rest, &mut skin);
    let side = skin
        .iter()
        .map(|p| p.0)
        .filter(|p| (p.y - at.y).abs() < h * 0.05 && (p.z - at.z).abs() < h * 0.08 && (s * p.x - thigh).abs() < h * 0.07)
        .map(|p| s * p.x)
        .fold(f32::MIN, f32::max);
    let side = if side == f32::MIN { thigh + h * 0.04 } else { side };
    // On the belt at the side, a little in front and above the hip bone.
    let point = vec3(s * side, at.y + h * 0.03, at.z + h * 0.03);
    let inv = m.inverse();
    let dir = |v: Vec3| inv.transform_vector3(v).normalize_or_zero();
    Some(HipBone { node, at: inv.transform_point3(point), down: dir(-Vec3::Y), fwd: dir(Vec3::Z), out: dir(s * Vec3::X) })
}

impl Models {
    /// The bones of model `id` that held items, backpacks and portraits go by.
    pub fn bones_used(&self, id: &str) -> Option<BonesUsed> {
        let l = self.get(id)?;
        let name = |n: usize| l.model.nodes[n].name.clone();
        Some(BonesUsed {
            right_hand: l.hands[0].as_ref().map(|h| name(h.node)),
            left_hand: l.hands[1].as_ref().map(|h| name(h.node)),
            back: l.back.map(|b| name(b.node)),
            hips: l.hip[0].map(|h| name(h.node)),
            head: l.model.node("head").map(name),
        })
    }

    /// The pose: live while the scene is collected and everywhere after [`Models::set_live`] (the
    /// game), with the clip's next pose and how far on the way there it is ([`Cell::next`]: a figure is
    /// drawn between them), else its picture at [`PX`] ([`Models::picture`]).
    pub fn pose(&self, db: &Database, req: &PoseReq) -> Option<Cell> {
        let mut cell = self.pose_with(db, req, true, PX, self.live_now())?;
        if cell.live.is_none() || req.bust {
            return Some(cell);
        }
        cell.once = req.once;
        if let Some((time, t)) = self.get(&req.look.model).and_then(|l| next_pose(l, req)).filter(|(_, t)| *t > 0.0) {
            if let Some(next) = self.pose_with(db, &PoseReq { time, ..*req }, true, PX, true) {
                cell.toward(&next, t);
            }
        }
        Some(cell)
    }

    /// The pose's picture at density `px` (picture pixels per world pixel; a portrait always at
    /// [`PX`]): drawn now when needed and the frame's budget ([`RENDERS_PER_FRAME`]) allows, else
    /// a nearby pose's meanwhile. The editor's thumbnails and workshops.
    pub fn picture(&self, db: &Database, req: &PoseReq, px: f32) -> Option<Cell> {
        self.pose_with(db, req, true, px, false)
    }

    /// Poses are live everywhere ([`Cell::live`]: the game's figures in the scene and in its
    /// windows), not only while the scene is collected (the editor's map view; its thumbnails and
    /// workshops keep pictures).
    pub fn set_live(&self, on: bool) {
        self.live.set(on);
    }

    /// The frame drawn now is (nearly) covered, by the fade of a map change: past [`COVERED_MS`]
    /// of new live poses a figure never seen before is left out of it (unseen under the black), so
    /// a map full of figures entered spreads their first poses over the first frames of its
    /// fade-in instead of making them all in one.
    pub fn set_covered(&self, on: bool) {
        self.covered.set(on);
    }

    /// The pose's picture, or live (the scene's tests).
    #[cfg(test)]
    pub(crate) fn pose_as(&self, db: &Database, req: &PoseReq, live: bool) -> Option<Cell> {
        self.pose_with(db, req, false, PX, live)
    }

    /// A live pose within the frame's budget, how many live poses are kept and how many this
    /// frame made, and the budget (the scene's tests).
    #[cfg(test)]
    pub(crate) fn pose_live_budgeted(&self, db: &Database, req: &PoseReq) -> (Option<Cell>, usize, u32, u32) {
        let cell = self.pose_with(db, req, true, PX, true);
        let c = self.cache.borrow();
        (cell, c.live.len(), c.live_now, LIVE_PER_FRAME)
    }

    /// Whether a pose asked for now is live: while the scene is collected or everywhere
    /// ([`Models::set_live`]).
    pub(super) fn live_now(&self) -> bool {
        self.live.get() || super::super::scene3d::capturing()
    }

    /// A mesh of live poses ([`FigureMesh`]) for the scene: its vertices with their bones (a
    /// model's own joints; one bone for what moves as one) and indices. None when it isn't loaded.
    pub fn figure_mesh(&self, key: &FigureMesh) -> Option<(Vec<gfx::scene::SkinnedVertex>, Vec<u32>)> {
        use gfx::scene::SkinnedVertex;
        let one = |position: Vec3, normal: Vec3, uv: Vec2, color: [u8; 4]| SkinnedVertex { position, uv, color, normal: vec4(normal.x, normal.y, normal.z, 0.0), joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0] };
        match key {
            FigureMesh::Model(id) => {
                let lying = self.lying.borrow();
                let l = self.get(id).or_else(|| lying.get(id))?;
                let m = &l.model;
                let vertices = m.vertices.iter().map(|v| SkinnedVertex { position: v.pos, uv: v.uv, color: v.color, normal: vec4(v.normal.x, v.normal.y, v.normal.z, 0.0), joints: v.joints, weights: v.weights }).collect();
                Some((vertices, m.indices.iter().map(|&i| i as u32).collect()))
            }
            FigureMesh::Rest(id) => {
                let l = self.get(id)?;
                let mut points = Vec::new();
                l.model.skin(&l.model.pose(None, 0.0), &mut points);
                let vertices = points.iter().zip(&l.model.vertices).map(|((p, n), v)| one(*p, *n, v.uv, v.color)).collect();
                Some((vertices, l.model.indices.iter().map(|&i| i as u32).collect()))
            }
            FigureMesh::Item(file) => {
                let m = self.item(file)?;
                let vertices = m.points.iter().zip(&m.uvs).zip(&m.colors).map(|(((p, n), uv), color)| one(*p, *n, *uv, *color)).collect();
                Some((vertices, m.indices.iter().map(|&i| i as u32).collect()))
            }
        }
    }

    /// [`Self::pose`] at density `px` (a portrait: always [`PX`]), within the frame's budget or
    /// (`budget` false) drawing its picture now; `live`: as meshes to draw live ([`Cell::live`]),
    /// no picture at all.
    pub(super) fn pose_with(&self, db: &Database, req: &PoseReq, budget: bool, px: f32, live: bool) -> Option<Cell> {
        let px = if req.bust { PX } else { px };
        // (An item lying on the ground: its still model, made when first asked for.)
        self.ensure_lying(db, &req.look.model);
        let lying = self.lying.borrow();
        let l = self.get(&req.look.model).or_else(|| lying.get(&req.look.model))?;
        // Busts use the rest pose: the head straight, facing the front.
        let (clip_name, frame, time) = if req.bust { (None, 0, 0.0) } else { clip_frame(l, req) };
        let anim = if req.bust { "@bust" } else { req.anim };
        let part_ids = parts_of(db, &req.look.model, req.look, req.gear);
        let parts: Vec<&Loaded> = part_ids.iter().filter_map(|id| self.get(id)).collect();
        let carried = crate::hands::carried_model(db, &req.gear.carrying).and_then(|id| self.get(&id));
        let key = PoseKey { model: req.look.model.clone(), colors: hash(&req.look.colors), gear: hash(req.gear), parts: hash(&part_ids), anim: anim.to_string(), frame, facing: req.facing as u8, turn: if req.bust { 0 } else { req.turn }, px: (px * 16.0).round() as u16, detail: if close_now() { 1 } else { hash(&applied()) } };
        if close_now() {
            // (A close view shows these models now: their textures read again for it stay.)
            let now = self.cache.borrow().frame;
            CLOSE_REREAD.with(|m| m.borrow_mut().iter_mut().filter(|(id, _, _)| *id == req.look.model || part_ids.contains(id)).for_each(|(_, _, seen)| *seen = now));
        }
        if live {
            let mut c = self.cache.borrow_mut();
            let now = c.frame;
            if let Some((cell, stamp)) = c.live.get_mut(&key) {
                *stamp = now;
                return Some(cell.clone());
            }
            // (A covered frame past its time: as over budget, and a figure never seen before waits.)
            let covered = budget && self.covered.get() && c.live_ms >= COVERED_MS;
            if covered || budget && c.live_now >= LIVE_PER_FRAME {
                // Over budget: the nearest moment of the same animation, else the same look facing
                // the same way in another one; a figure never seen before is made all the same (it
                // would be missing for a frame).
                let look = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.facing == key.facing && k.turn == key.turn && k.px == key.px;
                let near = |k: &PoseKey| if k.anim == key.anim { k.frame.abs_diff(key.frame) } else { u32::MAX };
                if let Some(cell) = c.live.iter().filter(|(k, _)| look(k)).min_by_key(|(k, _)| near(k)).map(|(_, (cell, _))| cell.clone()) {
                    return Some(cell);
                }
                if covered {
                    return None;
                }
            }
            c.live_now += 1;
            drop(c);
            let _t = crate::perf::span("pose_live");
            let t0 = crate::sys::now_secs();
            let p = posed(l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time, false);
            let s = shot(l, req, px, &p);
            let mut cell = cell_of(l, &p, &s);
            let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
            let near = !req.bust && l.lowest < l.height * 0.1;
            cell.live = Some(std::rc::Rc::new(Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, yaw: p.yaw, clip: clip_name.clone().unwrap_or_default(), moment: moment_of(l, clip_name.as_deref(), time), stand: l.height, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop: s.crop }));
            let mut c = self.cache.borrow_mut();
            c.live_made += 1;
            c.live_ms += (crate::sys::now_secs() - t0) * 1000.0;
            if c.live.len() >= LIVE_KEEP {
                c.live.retain(|_, (_, stamp)| *stamp + LIVE_FRAMES >= now);
                if c.live.len() >= LIVE_KEEP {
                    c.live.clear();
                }
            }
            c.live.insert(key, (cell.clone(), now));
            return Some(cell);
        }
        let mut c = self.cache.borrow_mut();
        let now = c.frame;
        if let Some((cell, stamp)) = c.poses.get_mut(&key) {
            *stamp = now;
            return Some(cell.clone());
        }
        if budget && c.renders >= RENDERS_PER_FRAME {
            // Over budget: the same pose at another density, else any frame of the same model,
            // colours and facing, to show meanwhile.
            let same = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.anim == key.anim && k.frame == key.frame && k.facing == key.facing && k.turn == key.turn;
            let near = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.facing == key.facing;
            let other = c.poses.keys().find(|k| same(k)).or_else(|| c.poses.keys().find(|k| near(k))).cloned()?;
            let (cell, stamp) = c.poses.get_mut(&other)?;
            *stamp = now;
            return Some(cell.clone());
        }
        c.renders += 1;
        c.renders_total += 1;
        let _t = crate::perf::span("pose_picture");
        drop(c);
        let cell = self.picture_of(l, &parts, carried, db, req, clip_name.as_deref(), time, px);
        self.cache.borrow_mut().keep(key, cell.clone());
        Some(cell)
    }
}

/// What animation `anim` plays: its own clip, else the idle one's.
fn map_of<'a>(l: &'a Core, anim: &str) -> Option<&'a ClipMap> {
    l.def.clip_of(anim).or_else(|| l.def.clip_of("idle"))
}

/// The turn about the vertical (radians) clip `clip` is drawn with when animation `anim` plays it: the one that makes it face the
/// front ([`Core::align`]), none where the animation keeps it as it was made ([`ClipMap::as_made`]).
pub(super) fn turn_of(l: &Core, anim: &str, clip: Option<&str>) -> f32 {
    let kept = |c: &str| map_of(l, anim).is_some_and(|m| m.as_made && m.clip == c);
    clip.filter(|c| !kept(c)).and_then(|c| l.align.get(c)).copied().unwrap_or(0.0)
}

/// The clip of a request, its frame number and the time in it.
pub(super) fn clip_frame(l: &Core, req: &PoseReq) -> (Option<String>, u32, f32) {
    let map = map_of(l, req.anim);
    let clip = map.and_then(|m| l.model.clip(&m.clip)).or_else(|| l.model.clips.first());
    let Some(clip) = clip else { return (None, 0, 0.0) };
    let fps = map.map_or(12.0, |m| m.fps).max(1.0);
    let n = ((clip.duration * fps).round() as u32).max(1);
    let frame = if req.once { ((req.time.clamp(0.0, 0.999) * n as f32) as u32).min(n - 1) } else { (req.time.max(0.0) * fps) as u32 % n };
    (Some(clip.name.clone()), frame, frame as f32 / fps)
}

/// The time to ask for to get the pose after `req`'s and how far on the way to it `req` is (0 to 1); None at the end of a clip played
/// once.
fn next_pose(l: &Core, req: &PoseReq) -> Option<(f32, f32)> {
    let map = map_of(l, req.anim);
    let clip = map.and_then(|m| l.model.clip(&m.clip)).or_else(|| l.model.clips.first())?;
    let fps = map.map_or(12.0, |m| m.fps).max(1.0);
    let n = ((clip.duration * fps).round() as u32).max(1);
    if n < 2 {
        return None;
    }
    if req.once {
        let at = req.time.clamp(0.0, 0.999) * n as f32;
        (at as u32 + 1 < n).then(|| ((at.floor() + 1.5) / n as f32, at.fract()))
    } else {
        let at = req.time.max(0.0) * fps;
        Some(((at.floor() + 1.5) / fps, at.fract()))
    }
}

/// How far through clip `clip` its time `time` is (0 to 1).
pub(super) fn moment_of(l: &Core, clip: Option<&str>, time: f32) -> f32 {
    clip.and_then(|c| l.model.clip(c)).map_or(0.0, |c| time / c.duration.max(1e-3))
}

/// The turn of a model facing `f` (radians about the vertical).
pub(crate) fn facing_yaw(f: Facing) -> f32 {
    match f {
        Facing::Down => 0.0,
        Facing::Left => -std::f32::consts::FRAC_PI_2,
        Facing::Right => std::f32::consts::FRAC_PI_2,
        Facing::Up => std::f32::consts::PI,
    }
}

/// A pose put together for drawing: the body's vertices turned to its facing, the pieces it
/// wears, what it holds or carries (mesh, item id, its far tip), the turn, the bones' places, where a camera looks (model units) and the same as meshes
/// with their bones (a live pose: [`LivePart`]).
pub(super) struct Posed {
    vertices: Vec<Vertex>,
    pub(super) pieces: Vec<Mesh>,
    pub(super) held: Vec<(Mesh, String, Vec3)>,
    /// The hands (right, left) and the chest in the pose's space ([`Cell::hands`], [`Cell::chest`]).
    hands: [Vec3; 2],
    chest: Vec3,
    pub(super) turn: Mat4,
    /// The way the figure faces (radians: [`Live::yaw`]).
    pub(super) yaw: f32,
    pub(super) world: Vec<Mat4>,
    target: Vec3,
    pub(super) parts: Vec<LivePart>,
}

impl Posed {
    /// Turns everything drawn a further `yaw` radians about the vertical.
    pub(super) fn turn_by(&mut self, yaw: f32) {
        let m = Mat4::from_rotation_y(yaw);
        let turn = |vs: &mut Vec<Vertex>| {
            for v in vs {
                v.position = m.transform_point3(v.position);
                let n = m.transform_vector3(v.normal.truncate());
                v.normal = vec4(n.x, n.y, n.z, 0.0);
            }
        };
        turn(&mut self.vertices);
        for mesh in self.pieces.iter_mut().chain(self.held.iter_mut().map(|(m, ..)| m)) {
            turn(&mut mesh.vertices);
        }
        for (_, _, tip) in &mut self.held {
            *tip = m.transform_point3(*tip);
        }
        for b in self.parts.iter_mut().flat_map(|p| p.bones.iter_mut()) {
            *b = m * *b;
        }
        // (A still turned on: its cloth stays as settled.)
        for p in &mut self.parts {
            (p.sway, p.cloth) = (None, None);
        }
        self.turn = m * self.turn;
    }

    /// Every point drawn.
    pub(super) fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.vertices.iter().map(|v| v.position).chain(self.pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(self.held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)))
    }
}

/// Puts a pose together ([`Posed`]) for a live pose, a picture and [`Models::still`] (`still`: its sheets of cloth hang
/// at rest; a live pose's are moved on by [`super::super::moving`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn posed<'a>(l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, items: &dyn Fn(&str) -> Option<&'a ItemMesh>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32, still: bool) -> Posed {
    let align = turn_of(l, req.anim, clip);
    posed_in(l, parts, carried, items, db, req, (clip.and_then(|n| l.model.clip(n)), align), time, still)
}

/// [`posed`] in a clip given by value (also one no file holds: [`Models::clip_pose`]) with the turn it is
/// drawn with ([`turn_of`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn posed_in<'a>(l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, items: &dyn Fn(&str) -> Option<&'a ItemMesh>, db: &Database, req: &PoseReq, (clip, align): (Option<&crate::model::Clip>, f32), time: f32, still: bool) -> Posed {
    let world = l.model.pose(clip, time);
    // (Skinned with the build's bone scales; the joints, for the hands and what is held, as posed.)
    let sw = l.skin_world(&world);
    let mut skinned = Vec::new();
    l.model.skin(&sw, &mut skinned);
    let extra = if req.bust { 0.0 } else { req.turn as f32 * std::f32::consts::FRAC_PI_4 + ISO_TURN };
    let facing = facing_yaw(req.facing) + extra;
    let yaw = facing + align;
    let turn = Mat4::from_rotation_y(yaw);
    let vertices: Vec<Vertex> = skinned
        .iter()
        .zip(&l.model.vertices)
        .map(|((p, n), v)| {
            let n = turn.transform_vector3(*n);
            Vertex { position: turn.transform_point3(*p), uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    // The same as meshes with their bones (a live pose): the body's joints in the pose.
    let body_bones = l.model.joints.iter().zip(&l.model.inverse_bind).map(|(&j, ib)| turn * sw[j] * *ib).collect();
    let drawn = l.drawn_most.max(req.look.scale());
    let mut live = vec![LivePart::new(FigureMesh::Model(l.def.id.clone()), texture_for(l, req.look, None, drawn), body_bones)];
    // The pieces it wears, in the body's pose.
    let pieces: Vec<Mesh> = parts
        .iter()
        .map(|p| {
            let bind = p.binds.borrow_mut().entry(l.def.id.clone()).or_insert_with(|| std::rc::Rc::new(p.model.bind_to(&l.model))).clone();
            // (As `Model::skin_on`: a joint the body lacks stays where it was bound.)
            let mut bones: Vec<Mat4> = bind.iter().zip(&p.model.inverse_bind).map(|(b, ib)| turn * b.and_then(|n| sw.get(n)).map_or(Mat4::IDENTITY, |w| *w * *ib)).collect();
            // (Moved on its bone by hand: all of it where it lies at rest, before its bones move it, so it goes with every clip as built.)
            let fit = fit_of(p, l);
            if let Some((f, _)) = fit {
                bones.iter_mut().for_each(|b| *b *= f);
            }
            // Its sway chains hang from the body, settled at rest in the pose.
            let wearer = Wearer { l, sw: &sw, world: &world, yaw };
            let cloth = sheet_pose(p, wearer, fit, still, &mut bones).map(std::rc::Rc::new);
            let sway = p.rig.as_ref().zip(p.def.sway.as_ref()).filter(|_| cloth.is_none()).and_then(|(rig, s)| sway_pose(rig, s, p, wearer, fit, &mut bones)).map(std::rc::Rc::new);
            p.model.skin_mats(&bones, &mut skinned);
            let vertices = skinned.iter().zip(&p.model.vertices).map(|((q, n), v)| Vertex { position: *q, uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
            let texture = texture_for(p, req.look, Some(&l.def), drawn);
            live.push(LivePart { sway, cloth, ..LivePart::new(FigureMesh::Model(p.def.id.clone()), texture.clone(), bones) });
            Mesh { vertices, indices: p.model.indices.clone(), texture }
        })
        .collect();
    // A bust looks at the head (its bone is at the head's base); a pose at the whole figure.
    let head_bone = l.model.node("head").map(|n| turn.transform_point3(world[n].w_axis.truncate()));
    let target = match (req.bust, head_bone) {
        (true, Some(hb)) => hb + vec3(0.0, l.height * 0.02, 0.0),
        (true, None) => vec3(0.0, l.height * 0.85, 0.0),
        _ => vec3(0.0, l.target_y, 0.0),
    };
    // The hands: grip point (a little past the wrist), grip axis and the forearm's direction
    // (where the knuckles point), in model space after the turn.
    let hand = |hb: &Option<HandBone>| -> Option<(Vec3, Vec3, Vec3)> {
        let (grip, axis, along) = hand_grip(l, &(*hb)?, &world);
        Some((turn.transform_point3(grip), turn.transform_vector3(axis), turn.transform_vector3(along)))
    };
    let hands3 = [hand(&l.hands[0]), hand(&l.hands[1])];
    let eq = req.gear.equipment();
    // (A carried prop is no item: it is put in front of the body below.)
    let layers: Vec<InHand> = if req.bust { Vec::new() } else { crate::hands::in_hands(db, &eq, &req.gear.carrying, None).into_iter().filter(|h| !h.carried).collect() };
    // Held items, placed (not drawn yet): their models shaded on the hand; with their far tips.
    let mut held: Vec<(Mesh, String, Vec3)> = Vec::new();
    // Out of combat a one-handed weapon hangs at the left hip, not in the hand; a second one, the
    // left hand's, at the right hip.
    let hips = [(l.hip[0], sheathed(db, req.gear, req.anim)), (l.hip[1], sheathed_offhand(db, req.gear, req.anim))]
        .map(|(hb, id)| hb.zip(id).and_then(|(hb, id)| db.item(id)?.model.as_ref().and_then(|m| items(&m.file).map(|mesh| (hb, id, m, mesh)))));
    // A two-handed one is slung across the back (a body without a back bone keeps it in the hands).
    let slung = l.back.zip(slung(db, req.gear, req.anim)).and_then(|(bb, id)| db.item(id)?.model.as_ref().and_then(|m| items(&m.file).map(|mesh| (bb, id, m, mesh))));
    for layer in &layers {
        if slung.is_some_and(|w| layer.hand == Hand::Both && w.1 == layer.id) {
            continue;
        }
        // (By the hand: two of the same weapon are told apart.)
        if hips[usize::from(layer.hand == Hand::Left)].is_some_and(|h| h.1 == layer.id) {
            continue;
        }
        let anchor = match layer.hand {
            Hand::Right => hands3[0].map(|h| h.0),
            Hand::Left => hands3[1].map(|h| h.0),
            // Between the fists when both are on it; hanging apart at the sides: the right one.
            Hand::Both => match (hands3[0], hands3[1]) {
                (Some(a), Some(b)) if (a.0 - b.0).length() < l.height * 0.3 => Some((a.0 + b.0) / 2.0),
                (a, b) => a.or(b).map(|h| h.0),
            },
        };
        let Some(anchor) = anchor else { continue };
        // The item's own 3D model: its mesh on the hand, the handle along the grip axis (an item
        // without a model isn't shown).
        let im = db.item(&layer.id).and_then(|d| d.model.as_ref()).and_then(|m| items(&m.file).map(|mesh| (m, mesh)));
        if let Some((spec, mesh)) = im {
            let one = match layer.hand {
                Hand::Right => hands3[0],
                Hand::Left => hands3[1],
                Hand::Both => hands3[0].or(hands3[1]),
            };
            let Some((_, thumb, along)) = one else { continue };
            let forward = turn.transform_vector3(Vec3::Z);
            let (to_axis, to_front) = match spec.hold {
                HoldStyle::Grip => match (layer.hand, hands3[0], hands3[1]) {
                    // Two-handed, both fists on it: along the line through them, the right
                    // hand's way (fists far apart, hanging at the sides: in the right hand).
                    (Hand::Both, Some(r), Some(lh)) if (l.height * 0.08..l.height * 0.3).contains(&(r.0 - lh.0).length()) => {
                        let d = (r.0 - lh.0).normalize_or_zero();
                        (out_of_fist(if d.dot(r.1) >= 0.0 { d } else { -d }, r.2), r.2)
                    }
                    _ => (out_of_fist(thumb, along), along),
                },
                // Up, leaning a little with the fist.
                HoldStyle::Upright => ((Vec3::Y * 2.0 + thumb).normalize_or(Vec3::Y), forward),
                HoldStyle::Hang => (-Vec3::Y, forward),
                // A backpack in the hand: carried by its top, upright.
                HoldStyle::Back => (Vec3::Y, forward),
                HoldStyle::Strap => {
                    // Turned to the front and out to the side of its hand.
                    let out = vec3(anchor.x, 0.0, anchor.z).normalize_or_zero();
                    (Vec3::Y, (forward + out * 0.7).normalize_or(forward))
                }
            };
            let (m, far, bone) = placed_item_at(spec, mesh, anchor, to_axis, to_front, spec.size * l.def.held_scale * PX / l.ppu);
            live.push(LivePart::new(FigureMesh::Item(spec.file.clone()), m.texture.clone(), vec![bone]));
            held.push((m, layer.id.clone(), far));
        }
    }
    for (hb, id, spec, mesh) in hips.into_iter().flatten() {
        // The handle at the belt, the blade down and a little back, its edge forward.
        let m = world[hb.node];
        let anchor = turn.transform_point3(m.transform_point3(hb.at));
        let v = |d: Vec3| turn.transform_vector3(m.transform_vector3(d)).normalize_or_zero();
        let (down, fwd, out) = (v(hb.down), v(hb.fwd), v(hb.out));
        // (Along the thigh: no outward tilt, the leg is narrower below.)
        let axis = (down - fwd * 0.45 - out * 0.05).normalize_or(down);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, axis, fwd, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart::new(FigureMesh::Item(spec.file.clone()), m.texture.clone(), vec![bone]));
        held.push((m, id.to_string(), far));
    }
    if let Some((bb, id, spec, mesh)) = slung {
        // Its handle over the right shoulder, the blade down across the back to the left hip, flat against it (over a
        // backpack).
        let m = world[bb.node];
        let v = |d: Vec3| turn.transform_vector3(m.transform_vector3(d)).normalize_or_zero();
        let (up, out) = (v(bb.up), v(bb.out));
        let right = up.cross(out).normalize_or_zero();
        let off = if req.gear.back.is_some() { 0.16 } else { 0.1 };
        let anchor = turn.transform_point3(m.transform_point3(bb.at)) + (up * 0.27 + right * 0.17 + out * off) * l.height;
        let axis = (-up - right * 0.6).normalize_or(-Vec3::Y);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, axis, right - up * 0.6, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart::new(FigureMesh::Item(spec.file.clone()), m.texture.clone(), vec![bone]));
        held.push((m, id.to_string(), far));
    }
    // A backpack on the upper back: against the back's skin, its top along the spine, its front
    // facing away from the body.
    let worn = req.gear.back.as_ref().filter(|_| !req.bust).and_then(|id| db.item(id)).and_then(|d| d.model.as_ref()).and_then(|m| items(&m.file).map(|mesh| (m, mesh)));
    if let (Some((spec, mesh)), Some(bb)) = (worn, l.back) {
        let m = world[bb.node];
        let anchor = turn.transform_point3(m.transform_point3(bb.at));
        let up = turn.transform_vector3(m.transform_vector3(bb.up)).normalize_or(Vec3::Y);
        let out = turn.transform_vector3(m.transform_vector3(bb.out)).normalize_or(-Vec3::Z);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, up, out, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart::new(FigureMesh::Item(spec.file.clone()), m.texture.clone(), vec![bone]));
        held.push((m, req.gear.back.clone().unwrap_or_default(), far));
    }
    // A carried prop: its own model, at the figure's scale as it stands on the map, upright in
    // front of the chest between the hands, turned with the figure (the clip's own turn left
    // out: that one only puts the figure's front where `facing` says).
    if let Some(p) = carried.filter(|_| !req.bust) {
        let face = Mat4::from_rotation_y(facing_yaw(req.facing) + extra);
        let (mesh, middle, bone) = carried_prop(p, l, &vertices, &hands3, face);
        live.push(LivePart::new(FigureMesh::Rest(p.def.id.clone()), mesh.texture.clone(), vec![bone]));
        held.push((mesh, req.gear.carrying.clone(), middle));
    }
    let (hands, chest) = body_points(l, &world, turn, &vertices, &hands3);
    Posed { vertices, pieces, held, hands, chest, turn, yaw: facing, world, target, parts: live }
}

/// A hand's grip in a pose (`world`, model space): the point it holds things at ([`ModelDef::grip`]:
/// past the wrist along the forearm, toward the palm), the grip axis (its thumb's side) and the
/// forearm's direction (where the knuckles point).
pub(super) fn hand_grip(l: &Core, hb: &HandBone, world: &[Mat4]) -> (Vec3, Vec3, Vec3) {
    let m = world[hb.node];
    let wrist = m.w_axis.truncate();
    let elbow = hb.parent.map_or(wrist - Vec3::Y, |p| world[p].w_axis.truncate());
    let along = (wrist - elbow).normalize_or_zero();
    let [reach, palm] = l.def.grip.unwrap_or(DEFAULT_GRIP);
    let grip = wrist + along * (reach * l.height) + Mat3::from_mat4(m).mul_vec3(hb.palm).normalize_or_zero() * (palm * l.height);
    (grip, Mat3::from_mat4(m).mul_vec3(hb.thumb).normalize_or_zero(), along)
}

/// The hands and the chest of a pose ([`Cell::hands`], [`Cell::chest`]) in its space: `vertices` its body turned,
/// `hands` the grips found.
fn body_points(l: &Loaded, world: &[Mat4], turn: Mat4, vertices: &[Vertex], hands: &[Option<(Vec3, Vec3, Vec3)>; 2]) -> ([Vec3; 2], Vec3) {
    let (lo, hi) = vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(v.position), hi.max(v.position)));
    let (lo, hi) = if lo.x <= hi.x { (lo, hi) } else { (Vec3::ZERO, Vec3::Y * l.height) };
    let chest = match l.back.and_then(|b| world.get(b.node)) {
        Some(m) => turn.transform_point3(m.w_axis.truncate()),
        None => vec3((lo.x + hi.x) / 2.0, lo.y + (hi.y - lo.y) * 0.6, (lo.z + hi.z) / 2.0),
    };
    // (No hands: in front of the chest, as far as the body reaches that way.)
    let front = turn.transform_vector3(Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let reach = vertices.iter().map(|v| (v.position - chest).dot(front)).fold(0.0f32, f32::max);
    let ahead = chest + front * reach;
    (hands.map(|h| h.map_or(ahead, |h| h.0)), chest)
}

/// The screen's right, its down and the direction back toward the camera, for a view `e`
/// radians from above (model units).
pub(super) fn view_axes(e: f32) -> (Vec3, Vec3, Vec3) {
    (Vec3::X, -vec3(0.0, e.cos(), -e.sin()), vec3(0.0, e.sin(), e.cos()))
}

/// The camera a pose is seen with ([`shot`]): `req`'s view (a portrait's from a
/// little above at the head) of a frame of `fw` x `fh` pixels at `ppu` pixels per model unit
/// looking at `target` (model units), the frame's middle `shift` pixels off the standard
/// frame's: model point -> frame pixel (y down).
#[allow(clippy::too_many_arguments)]
fn pose_camera(l: &Loaded, bust: bool, target: Vec3, fw: u32, fh: u32, ppu: f32, shift: Vec2) -> Camera3D {
    let e = if bust { BUST_ELEVATION } else { ELEVATION }.to_radians();
    let (screen_right, screen_down, back) = view_axes(e);
    let target = target + screen_right * (shift.x / ppu) + screen_down * (shift.y / ppu);
    let span = if bust { l.height * 0.42 } else { fh as f32 / ppu };
    // (Back far enough, and deep enough, for the whole model: models made in world pixels, the
    // town walls' and the ship's kits, reach hundreds of units; the rest stays 50 units back.)
    let away = (l.reach * 3.0).max(50.0);
    Camera3D {
        position: target + back * away,
        target,
        up: Vec3::Y,
        fovy: span,
        aspect: Some(fw as f32 / fh as f32),
        projection: Projection::Orthographics,
        z_near: 0.1,
        z_far: away * 2.0,
    }
}

/// Model point -> pixel of a frame of `fw` x `fh` pixels seen through `cam` (y down).
fn projector(cam: &Camera3D, fw: u32, fh: u32) -> impl Fn(Vec3) -> Vec2 {
    let view = cam.matrix();
    move |p: Vec3| {
        let q = view.project_point3(p);
        vec2((q.x + 1.0) / 2.0 * fw as f32, (1.0 - q.y) / 2.0 * fh as f32)
    }
}

/// How a pose's picture is laid out ([`shot`]): its camera, the frame (`w` x `h` pixels, the
/// standard frame `w0` x `h0` in it, `left` and `top` of room beside it), the part of the cell
/// that is kept (`crop`), the density's factor and what the figure covers in the standard frame.
#[derive(Clone)]
pub(super) struct Shot {
    target: Vec3,
    bust: bool,
    ppu: f32,
    shift: Vec2,
    pub(super) w: u32,
    pub(super) h: u32,
    w0: u32,
    h0: u32,
    left: u32,
    top: u32,
    pub(super) crop: Rect,
    k: f32,
    flo: Vec2,
    fhi: Vec2,
}

/// Lays out pose `p` of `l` at density `px` ([`Shot`]).
pub(super) fn shot(l: &Loaded, req: &PoseReq, px: f32, p: &Posed) -> Shot {
    let Posed { vertices, pieces, held, target, .. } = p;
    let target = *target;
    let camera = |fw: u32, fh: u32, ppu: f32, shift: Vec2| pose_camera(l, req.bust, target, fw, fh, ppu, shift);
    // The frame at `k` times the standard frame's density: its size, pixels per model unit, what the
    // figure itself covers in it and how much it grows each way (left, right,
    // top, bottom) by whatever sticks out of it (a spear, a swung arm), in steps of 8 pixels and at
    // most one and a half figures each way.
    let even = |v: f32| ((v.round() as u32) + 1) & !1;
    let layout_at = |k: f32| {
        let (w, h, ppu) = if req.bust { (BUST, BUST, l.ppu) } else { (even(l.frame.0 as f32 * k).max(2), even(l.frame.1 as f32 * k).max(2), l.ppu * k) };
        let to_px0 = projector(&camera(w, h, ppu, Vec2::ZERO), w, h);
        let (mut flo, mut fhi) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
        for p in vertices.iter().map(|v| v.position).chain(pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position))) {
            let s = to_px0(p);
            (flo, fhi) = (flo.min(s), fhi.max(s));
        }
        let grow = if req.bust {
            [0, 0, 0, 0]
        } else {
            let (mut lo, mut hi) = (vec2(0.0, 0.0), vec2(w as f32, h as f32));
            let points = vertices.iter().map(|v| v.position).chain(pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)));
            for p in points {
                let s = to_px0(p);
                (lo, hi) = (lo.min(s), hi.max(s));
            }
            // (Wide objects, a cart or a market stall, reach further than a figure's arms. A model
            // that never moves is all there is to frame: nothing of it is left out.)
            let (lo3, hi3) = l.model.bounds();
            let across = (hi3.x - lo3.x).max(hi3.z - lo3.z) * ppu;
            let still = l.model.clips.is_empty() && l.model.joints.len() <= 1;
            let cap = if still { f32::INFINITY } else { (l.def.height.max(4.0) * PX * k * 1.5).max(across * 1.2) };
            let grow = |d: f32| if d <= 0.0 { 0 } else { (((d + 2.0).min(cap) / 8.0).ceil() * 8.0) as u32 };
            [grow(-lo.x), grow(hi.x - w as f32), grow(-lo.y), grow(hi.y - h as f32)]
        };
        (w, h, ppu, flo, fhi, grow)
    };
    // The density asked for, lowered for a pose too big for one picture.
    let mut k = if req.bust { 1.0 } else { px / PX };
    let mut lay = layout_at(k);
    let side = |lay: &(u32, u32, f32, Vec2, Vec2, [u32; 4])| (lay.0 + lay.5[0] + lay.5[1]).max(lay.1 + lay.5[2] + lay.5[3]) + 2;
    if side(&lay) > RENDER_MAX {
        k *= (RENDER_MAX - 32) as f32 / side(&lay) as f32;
        lay = layout_at(k);
    }
    let (w0, h0, ppu, flo, fhi, [left, right, top, bottom]) = lay;
    let (w, h) = (w0 + left + right, h0 + top + bottom);
    let shift = vec2((right as f32 - left as f32) / 2.0, (bottom as f32 - top as f32) / 2.0);
    // What of the cell (the picture with a clear pixel around it: (w + 2) x (h + 2)) is drawn: the
    // figure with what it wears and holds, a pixel more each way. Only that part is kept (the rest
    // is clear): a person standing in the middle of a roomy frame takes half the room.
    let whole = vec2((w + 2) as f32, (h + 2) as f32);
    let at = vec2(left as f32, top as f32);
    // (Not a portrait: it keeps its whole frame.)
    let crop = if req.bust || flo.x > fhi.x {
        Rect::new(0.0, 0.0, whole.x, whole.y)
    } else {
        let (lo, hi) = (flo + at, fhi + at + vec2(2.0, 2.0));
        let (lo, hi) = ((lo - vec2(1.0, 1.0)).floor().max(Vec2::ZERO), (hi + vec2(1.0, 1.0)).ceil().min(whole));
        if hi.x > lo.x && hi.y > lo.y { Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y) } else { Rect::new(0.0, 0.0, whole.x, whole.y) }
    };
    Shot { target, bust: req.bust, ppu, shift, w, h, w0, h0, left, top, crop, k, flo, fhi }
}

impl Shot {
    /// The camera the whole frame is rendered with.
    pub(super) fn cam(&self, l: &Loaded) -> Camera3D {
        pose_camera(l, self.bust, self.target, self.w, self.h, self.ppu, self.shift)
    }
}

/// The cell of pose `p` laid out as `s` says, without a picture: its size, feet, head, standard
/// frame, what it covers and the tips of what it holds, in the cell's pixels.
pub(super) fn cell_of(l: &Loaded, p: &Posed, s: &Shot) -> Cell {
    let to_px = projector(&s.cam(l), s.w, s.h);
    let crop = s.crop;
    // (Places in the cell, then in the crop.)
    let off = vec2(crop.x, crop.y);
    let feet = to_px(Vec3::ZERO) + vec2(1.0, 1.0) - off;
    let head = l.model.node("head").map(|n| to_px(p.turn.transform_point3(p.world[n].w_axis.truncate())) + vec2(1.0, 1.0) - off);
    let base = Rect::new(s.left as f32 - crop.x, s.top as f32 - crop.y, (s.w0 + 2) as f32, (s.h0 + 2) as f32);
    // (With the clear pixel around it, inside the cell.)
    let whole = vec2((s.w + 2) as f32, (s.h + 2) as f32);
    let at = vec2(s.left as f32, s.top as f32);
    let (dlo, dhi) = ((s.flo + at).floor().max(Vec2::ZERO), (s.fhi + at + vec2(2.0, 2.0)).ceil().min(whole));
    let drawn = if dhi.x > dlo.x && dhi.y > dlo.y { Rect::new(dlo.x - crop.x, dlo.y - crop.y, dhi.x - dlo.x, dhi.y - dlo.y) } else { Rect::new(0.0, 0.0, crop.w, crop.h) };
    let tips = p.held.iter().map(|(_, id, tip)| (id.clone(), to_px(*tip) + vec2(1.0, 1.0) - off)).collect();
    // (The pose's space turned back to the world's, as the scene draws it, in world pixels.)
    let world = Mat4::from_scale(Vec3::splat(l.def.height.max(4.0) / l.height)) * Mat4::from_rotation_y(-ISO_TURN);
    let grips = p.hands.map(|h| to_px(h) + vec2(1.0, 1.0) - off);
    let hands = p.hands.map(|h| world.transform_point3(h));
    let chest = world.transform_point3(p.chest);
    Cell { picture: None, rect: Rect::new(0.0, 0.0, crop.w, crop.h), base, feet, head, tips, hands, grips, chest, drawn, px: PX * s.k, live: None, next: None, once: false }
}

/// The longest side of a carried prop, in parts of the figure's height.
const ARMFUL: f32 = 0.36;

/// A carried prop's model `p` placed in figure `l`'s pose (posed vertices `body`, grip points of
/// the hands `hands`, the figure's front turn `face`): as large as it stands on the map beside the
/// figure (at most an [`ARMFUL`]), its middle a little above the hands (its bottom no lower than the knees),
/// its back against the front of the chest, its front the figure's front. With its middle.
fn carried_prop(p: &Loaded, l: &Loaded, body: &[Vertex], hands: &[Option<(Vec3, Vec3, Vec3)>; 2], face: Mat4) -> (Mesh, Vec3, Mat4) {
    let world = p.model.pose(None, 0.0);
    let mut points = Vec::new();
    p.model.skin(&world, &mut points);
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (q, _)| (lo.min(*q), hi.max(*q)));
    // Prop units into the figure's: both as large as their definitions draw them on the map, but
    // no side longer than an armful (a crate as large as the figure would hide it).
    let longest = (hi - lo).max_element().max(1e-3);
    let k = (p.ppu / l.ppu).min(ARMFUL * l.height / longest);
    let (size, mid) = ((hi - lo) * k, (lo + hi) / 2.0);
    let front = face.transform_vector3(Vec3::Z);
    // The hands' height (hanging at the sides while walking, a little lower or higher).
    let hand_y = match (hands[0], hands[1]) {
        (Some(a), Some(b)) => (a.0.y + b.0.y) / 2.0,
        (a, b) => a.or(b).map_or(l.height * 0.45, |h| h.0.y),
    };
    let y = (hand_y + l.height * 0.06).max(size.y / 2.0 + l.height * 0.15);
    // The front of the chest: the body's points between the hands and the shoulders (the arms
    // hang below that band, so a swing doesn't push the prop about).
    let band = (hand_y + l.height * 0.08)..(l.height * 0.8);
    let chest = body.iter().filter(|v| band.contains(&v.position.y)).map(|v| v.position.dot(front)).fold(f32::MIN, f32::max);
    let chest = if chest > f32::MIN { chest } else { l.height * 0.12 };
    let centre = front * (chest + size.z / 2.0) + Vec3::Y * y;
    let place = |q: Vec3| centre + face.transform_vector3((q - mid) * k);
    let vertices = points
        .iter()
        .zip(&p.model.vertices)
        .map(|((q, n), v)| {
            let n = face.transform_vector3(*n);
            Vertex { position: place(*q), uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    let bone = Mat4::from_translation(centre) * face * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-mid);
    (Mesh { vertices, indices: p.model.indices.clone(), texture: texture_for(p, &Appearance::default(), None, 1.0) }, centre, bone)
}
