//! One model looked at from any side in any moment of any clip, for the editor: the camera that goes round it
//! ([`Orbit`]), the pose of a clip by its name or by value with its joints' places ([`Models::clip_pose`]), and its
//! picture through the scene's pass ([`Models::clip_picture`]).

use super::*;
use crate::model::Clip;

/// Room left round the model in the picture at zoom 1 (a swung arm reaches past the model at rest).
const ORBIT_ROOM: f32 = 1.15;

/// How far the picture's middle goes from the model's, in radii of its sphere ([`Orbit::pan_by`]).
const PAN_MAX: f32 = 1.5;

/// Where one model is looked at from: orthographic, as the game's camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// The model's turn about the vertical in degrees: 0 = its front to the viewer, above it its front goes to the right.
    pub yaw: f32,
    /// How far from above it is seen, in degrees: 0 = level, 90 = straight down, below 0 = from underneath.
    pub elevation: f32,
    /// 1 = the whole model from any side, 2 = twice as large.
    pub zoom: f32,
    /// How far what is in the picture's middle lies from the model's middle: in the model's space, in parts of its sphere's
    /// radius ([`Orbit::pan_by`], [`ClipPose::centre`]). The view turns and zooms about that place.
    pub pan: Vec3,
}

impl Default for Orbit {
    /// As the game sees a figure looking south.
    fn default() -> Orbit {
        Orbit { yaw: ISO_TURN.to_degrees(), elevation: ELEVATION, zoom: 1.0, pan: Vec3::ZERO }
    }
}

impl Orbit {
    /// The model's turn. (The model is turned rather than the camera moved round it: the light stays where the game's
    /// is, up on the viewer's left, and no side is dark.)
    fn turn(&self) -> Mat4 {
        Mat4::from_rotation_y(self.yaw.to_radians())
    }

    /// The way to the viewer in the model's space: what turns about it turns in the picture, against the clock.
    pub fn to_viewer(&self) -> Vec3 {
        self.turn().inverse().transform_vector3(view_axes(self.elevation.to_radians()).2)
    }

    /// The picture's right and down in the model's space.
    fn plane(&self) -> (Vec3, Vec3) {
        let (right, down, _) = view_axes(self.elevation.to_radians());
        let back = self.turn().inverse();
        (back.transform_vector3(right), back.transform_vector3(down))
    }

    /// Moves what is seen by `d` pixels (x right, y down) of a picture `size` large, as a drag does. The picture's middle stays within
    /// [`PAN_MAX`] radii of the model's, so the model isn't lost.
    pub fn pan_by(&mut self, d: Vec2, size: Vec2) {
        let (right, down) = self.plane();
        let radii = 2.0 * ORBIT_ROOM / self.zoom.max(1e-3) / size.min_element().max(1.0);
        self.pan = (self.pan - (right * d.x + down * d.y) * radii).clamp_length_max(PAN_MAX);
    }

    /// The picture's middle put `to` from the model's as it is seen now: x to the right, y up, in parts of the sphere's radius.
    pub fn pan_to(&mut self, to: Vec2) {
        let (right, down) = self.plane();
        self.pan = (right * to.x - down * to.y).clamp_length_max(PAN_MAX);
    }

    /// Where the picture's middle is now ([`Orbit::pan_to`]'s numbers).
    pub fn panned(&self) -> Vec2 {
        let (right, down) = self.plane();
        vec2(self.pan.dot(right), -self.pan.dot(down))
    }

    /// The turned model's space -> clip space.
    fn lens(&self, middle: Vec3, radius: f32, size: Vec2) -> Mat4 {
        let (_, down, back) = view_axes(self.elevation.to_radians());
        let target = self.turn().transform_point3(middle + self.pan * radius);
        let aspect = size.x.max(1.0) / size.y.max(1.0);
        let radius = radius.max(1e-4);
        // (Deep enough for a pose that leaves the sphere, however close the view.)
        let away = radius * 10.0;
        Camera3D {
            position: target + back * away,
            target,
            // (The picture's own up: straight from above the vertical is none.)
            up: -down,
            fovy: 2.0 * radius * ORBIT_ROOM / self.zoom.max(1e-3) / aspect.min(1.0),
            aspect: Some(aspect),
            projection: Projection::Orthographics,
            z_near: 0.0,
            z_far: away * 2.0,
        }
        .matrix()
    }

    /// The place under pixel `at` of a picture `size` large ([`Orbit::matrix`]'s sphere), as far from the viewer as `through`: what a drag of
    /// that place in the plane of the view comes to.
    pub fn under(&self, middle: Vec3, radius: f32, size: Vec2, at: Vec2, through: Vec3) -> Vec3 {
        let m = self.matrix(middle, radius, size);
        let depth = m.project_point3(through).z;
        m.inverse().project_point3(vec3(at.x / size.x.max(1.0) * 2.0 - 1.0, 1.0 - at.y / size.y.max(1.0) * 2.0, depth))
    }

    /// The model's space (its front +Z, y up) -> clip space (OpenGL's: -1 to 1 each way, y up) of a picture `size`
    /// large, looking at the sphere of `radius` round `middle`, which fills it at zoom 1 and without a pan.
    pub fn matrix(&self, middle: Vec3, radius: f32, size: Vec2) -> Mat4 {
        self.lens(middle, radius, size) * self.turn()
    }
}

/// What a model is posed in ([`Models::clip_pose`]).
#[derive(Clone, Copy, Debug)]
pub enum ClipOf<'a> {
    /// Its rest pose.
    Rest,
    /// A clip its files hold, by the clip's name (mapped to an animation or not), turned to the front as the game turns it: not
    /// when an animation plays it as it was made ([`ClipMap::as_made`]).
    Named(&'a str),
    /// The same as it was made, whatever plays it: one made in the editor.
    Made(&'a str),
    /// A clip held in memory, as it is; its tracks name the model's nodes by their places in [`Model::nodes`].
    Given(&'a Clip),
}

/// A joint of a posed model.
#[derive(Clone, Debug)]
pub struct PosedJoint {
    pub name: String,
    /// Its parent among the pose's joints.
    pub parent: Option<usize>,
    /// Its axes and its place in the model's space.
    pub place: Mat4,
}

impl PosedJoint {
    /// Where it is, in the model's space.
    pub fn at(&self) -> Vec3 {
        self.place.w_axis.truncate()
    }
}

/// A model in a moment of a clip ([`Models::clip_pose`]), in the model's space: its own units, the feet at the origin,
/// y up, its front +Z.
pub struct ClipPose {
    pub joints: Vec<PosedJoint>,
    /// The sphere round the model at rest with what it wears and holds: the same in every moment, so a picture of it stays still.
    pub middle: Vec3,
    pub radius: f32,
    /// How far the whole clip is turned about the vertical so that it faces the front (radians;
    /// [`crate::model::Model::facing_of`]; 0 for one kept as made): part of every joint's place.
    pub facing: f32,
    /// Its meshes with their bones (none without a graphics device).
    pub(super) parts: Vec<LivePart>,
    pub(super) scale: f32,
    pub(super) stand: f32,
    pub(super) near: bool,
}

impl ClipPose {
    /// How many world pixels one unit of the model's space is, as the game draws it (its definition's height).
    pub fn pixels(&self) -> f32 {
        self.scale
    }

    /// `view` looking at place `at` of the model's space: it is in the picture's middle.
    pub fn centre(&self, view: &mut Orbit, at: Vec3) {
        view.pan = (at - self.middle) / self.radius.max(1e-4);
    }

    /// The model's space -> the pixels of a picture `size` large seen as `view` (x right, y down): what
    /// [`Models::clip_picture`] draws through, for drawing over it and for what lies under a click.
    pub fn to_picture(&self, view: &Orbit, size: Vec2) -> impl Fn(Vec3) -> Vec2 {
        let m = view.matrix(self.middle, self.radius, size);
        move |p| {
            let q = m.project_point3(p);
            vec2((q.x + 1.0) / 2.0 * size.x, (1.0 - q.y) / 2.0 * size.y)
        }
    }
}

/// The joints of `l` posed in `clip` (turned by `align` so that it faces the front) at `time`.
pub(super) fn posed_joints(l: &Core, clip: Option<&Clip>, align: f32, time: f32) -> Vec<PosedJoint> {
    let turn = Mat4::from_rotation_y(align);
    let world = l.model.pose(clip, time);
    let rest = l.model.joints_at_rest();
    rest.iter().map(|(node, name, _, parent)| PosedJoint { name: name.clone(), parent: parent.and_then(|p| rest.iter().position(|r| r.0 == p)), place: turn * world[*node] }).collect()
}

impl Core {
    /// The turn of [`ClipOf::Named`].
    fn turn_by_name(&self, clip: &str) -> f32 {
        let kept = self.def.clips.iter().any(|m| m.as_made && m.clip == clip);
        self.align.get(clip).copied().filter(|_| !kept).unwrap_or(0.0)
    }
}

impl Models {
    /// How far clip `clip` of model `id` is turned about the vertical where it is shown by its name (radians; [`ClipOf::Named`]).
    pub fn clip_turn(&self, id: &str, clip: &str) -> f32 {
        self.get(id).map_or(0.0, |l| l.turn_by_name(clip))
    }

    /// Look `look` posed in `clip` at `time` seconds (held between the clip's start and its end: looping is the
    /// caller's), with the pieces it wears, nothing in its hands. None when its model isn't loaded or has no clip of
    /// that name.
    pub fn clip_pose(&self, db: &Database, look: &Appearance, clip: ClipOf, time: f32) -> Option<ClipPose> {
        self.clip_pose_with(db, look, &Gear::default(), clip, time)
    }

    /// [`Models::clip_pose`] with what `gear` holds and wears, each thing where an animation's picture has it: `gear.ready` keeps a
    /// weapon in the hand, else it hangs at the hip or on the back. The sphere looked at takes in what it holds at rest.
    pub fn clip_pose_with(&self, db: &Database, look: &Appearance, gear: &Gear, clip: ClipOf, time: f32) -> Option<ClipPose> {
        let look = self.look_of(look);
        let l = self.get(&look.model)?;
        let (clip, align) = match clip {
            ClipOf::Rest => (None, 0.0),
            ClipOf::Named(n) => (Some(l.model.clip(n)?), l.turn_by_name(n)),
            ClipOf::Made(n) => (Some(l.model.clip(n)?), 0.0),
            ClipOf::Given(c) => (Some(c), 0.0),
        };
        // (A clip's very end would be its start again: `Model::pose` loops.)
        let time = clip.map_or(0.0, |c| time.min(c.duration.next_down()).max(0.0));
        let ids = parts_of(db, &look.model, &look, gear);
        let worn: Vec<&Loaded> = ids.iter().filter_map(|id| self.get(id)).collect();
        // (A kit's body ends at the trousers: its legs are a piece, and its bones go on to the toes.)
        let rest = l.model.joints_at_rest().into_iter().map(|j| (j.2, j.2));
        let (lo, hi) = worn.iter().map(|p| p.model.bounds()).chain(rest).fold(l.model.bounds(), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        let (middle, mut radius) = ((lo + hi) / 2.0, (hi - lo).length() / 2.0);
        let parts = if gfx::ready() {
            let req = PoseReq { look: &look, gear, anim: "idle", time, once: true, facing: Facing::Down, turn: 0, bust: false };
            if [&gear.weapon, &gear.offhand, &gear.back].iter().any(|i| i.is_some()) {
                // (Of the rest pose, whatever the moment: the picture stays still while the clip plays.)
                let mut p = posed_in(l, &[], None, &|f: &str| self.item(f), db, &req, (None, 0.0), 0.0, true);
                p.turn_by(-ISO_TURN);
                radius = p.held.iter().flat_map(|(m, ..)| &m.vertices).map(|v| (v.position - middle).length()).fold(radius, f32::max);
            }
            let mut p = posed_in(l, &worn, None, &|f: &str| self.item(f), db, &req, (clip, align), time, true);
            p.turn_by(-ISO_TURN);
            p.parts
        } else {
            Vec::new()
        };
        Some(ClipPose { joints: posed_joints(l, clip, align, time), middle, radius, facing: align, parts, scale: l.def.height.max(4.0) / l.height, stand: l.height, near: l.lowest < l.height * 0.1 })
    }

    /// `pose` seen as `view`, for `w` x `h` pixels (the picture may be twice as large: drawn into that size it is
    /// smoothed), drawn through the scene's pass as the game's windows draw figures.
    /// Premultiplied; valid until the next picture of the same size is drawn.
    pub fn clip_picture(&self, pose: &ClipPose, view: &Orbit, w: u32, h: u32) -> Option<Texture2D> {
        let size = vec2(w as f32, h as f32);
        let turn = view.turn();
        let parts = pose.parts.iter().map(|p| LivePart { bones: p.bones.iter().map(|b| turn * *b).collect(), ..p.clone() }).collect();
        let (lo, hi) = (pose.middle - Vec3::splat(pose.radius), pose.middle + Vec3::splat(pose.radius));
        let live = Live { parts, scale: pose.scale, lo, hi, near: pose.near, bust: false, yaw: view.yaw.to_radians(), clip: String::new(), moment: 0.0, stand: pose.stand, view: view.lens(pose.middle, pose.radius, size), frame: size, crop: Rect::new(0.0, 0.0, size.x + 2.0, size.y + 2.0) };
        // (Without the clear pixel round a pose's cell.)
        super::super::scene3d::live_picture(self, &live, Rect::new(1.0, 1.0, size.x, size.y), w, h)
    }
}
