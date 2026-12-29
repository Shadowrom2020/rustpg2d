//! A piece moved, turned and sized on a bone of the body that wears it ([`crate::defs::PartFit`]): the fit as one matrix in the space the
//! piece lies in at rest ([`fit_of`]), put before the piece's bones wherever a pose is put together (`posed.rs`), its cloth's rest shape with it
//! (`clothed.rs`); and the bone's axes for the editor's gimbal ([`Models::seat`]).

use super::*;
use crate::defs::PartFit;
use gfx::math::EulerRot;

impl PartFit {
    /// Its turn: about X, then the turned Y, then the turned Z, as the clip editor's numbers.
    pub fn turned(&self) -> Quat {
        let [x, y, z] = self.turn.map(f32::to_radians);
        Quat::from_euler(EulerRot::XYZ, x, y, z)
    }

    /// The fit in its bone's space (its joint at the origin, its axes one long) of a body `height` units tall.
    pub fn within(&self, height: f32) -> Mat4 {
        Mat4::from_scale_rotation_translation(Vec3::splat(self.size()), self.turned(), Vec3::from(self.offset) * height)
    }

    /// It in words: "fitted on dwarf by Head: moved 0, 0.02, 0 of its height, turned 0, 10, 0 degrees, size 1.1".
    pub fn said(&self) -> String {
        let three = |v: [f32; 3], by: f32| v.map(|n| ((n * by).round() / by + 0.0).to_string()).join(", ");
        format!(
            "fitted on {} by {}: moved {} of its height, turned {} degrees, size {}",
            if self.body.is_empty() { "every figure" } else { &self.body },
            if self.bone.trim().is_empty() { "its main bone" } else { self.bone.trim() },
            three(self.offset, 1000.0),
            three(self.turn, 10.0),
            (self.scale * 1000.0).round() / 1000.0
        )
    }

    /// [`PartFit::scale`] within reason: nothing vanishes or turns inside out.
    pub fn size(&self) -> f32 {
        if self.scale.is_finite() { self.scale.clamp(0.05, 20.0) } else { 1.0 }
    }
}

/// The bone a piece is set by on a body ([`Models::seat`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    /// Its name in the body's skeleton.
    pub bone: String,
    /// The bone's joint and axes where the piece lies at rest, no scale in them.
    pub rest: Mat4,
    /// The same from the joint's place in a pose ([`PosedJoint::place`]).
    pub from_joint: Mat4,
    /// The body's standing height in its own units.
    pub height: f32,
}

/// Where joint `name` of `p` (its own, else the body's) lies at rest: its bind matrix as joint and axes, and what leads to that from the joint.
fn rest_of(p: &Model, body: &Model, name: &str) -> Option<(Mat4, Mat4)> {
    let of = |m: &Model| m.joints.iter().position(|&j| m.nodes[j].name.eq_ignore_ascii_case(name)).map(|k| m.inverse_bind[k]);
    let ib = of(p).or_else(|| of(body))?;
    let (_, r, t) = ib.inverse().to_scale_rotation_translation();
    let rest = Mat4::from_rotation_translation(r.normalize(), t);
    Some((rest, ib * rest))
}

/// The bone of the body that moves most of piece `p`; of one that is all cloth, the bone it hangs from.
fn main_bone(p: &Loaded) -> Option<&str> {
    let own = p.grid.as_ref().map_or(usize::MAX, |g| g.first);
    let name = |k: usize| p.model.nodes[p.model.joints[k]].name.as_str();
    let mut sum = vec![0.0f32; p.model.joints.len()];
    for v in &p.model.vertices {
        for k in 0..4 {
            if let Some(s) = sum.get_mut(v.joints[k] as usize) {
                *s += v.weights[k];
            }
        }
    }
    let most = sum.iter().enumerate().filter(|(k, s)| **s > 0.0 && *k < own && !super::super::sway::is_sway_bone(name(*k))).max_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| name(k));
    let anchor = p.grid.as_ref().map(|g| g.anchor).or_else(|| p.rig.as_ref()?.chains.first().map(|c| c.anchor));
    most.or_else(|| anchor.map(|n| p.model.nodes[n].name.as_str()))
}

/// How piece `p` sits on body `l` otherwise than it was built, where it lies at rest: the matrix and its size. None for one that sits as built, or whose
/// bone neither has (the model check says so).
pub(super) fn fit_of(p: &Loaded, l: &Loaded) -> Option<(Mat4, f32)> {
    let fit = p.def.part.as_ref()?.fit_on(&l.def.id).filter(|f| !f.as_built())?;
    let bone = if fit.bone.trim().is_empty() { main_bone(p)? } else { fit.bone.trim() };
    let (rest, _) = rest_of(&p.model, &l.model, bone)?;
    Some((rest * fit.within(l.height) * rest.inverse(), fit.size()))
}

impl Loaded {
    /// Its sheet of cloth as it sits on body `body` with `fit` ([`fit_of`]).
    pub(super) fn grid_on(&self, body: &str, fit: Option<(Mat4, f32)>) -> Option<std::sync::Arc<super::super::cloth::Grid>> {
        let grid = self.grid.as_ref()?;
        let Some((m, scale)) = fit else { return Some(grid.clone()) };
        if let Some((_, g)) = self.sheets.borrow().get(body).filter(|s| s.0 == m) {
            return Some(g.clone());
        }
        let g = std::sync::Arc::new(grid.moved(m, scale));
        self.sheets.borrow_mut().insert(body.to_string(), (m, g.clone()));
        // (How near it may come to the limbs is by where it lies.)
        self.rooms.borrow_mut().clear();
        Some(g)
    }

    /// What the model check says of the fits of a piece.
    pub(super) fn fit_notes(&self, body: impl Fn(&str) -> Option<bool>) -> Vec<String> {
        let mut out = Vec::new();
        for f in self.def.part.iter().flat_map(|p| &p.fitted) {
            out.push(f.said());
            let own = f.bone.trim().is_empty() || self.model.joints.iter().any(|&j| self.model.nodes[j].name.eq_ignore_ascii_case(f.bone.trim()));
            if !own && body(f.bone.trim()) == Some(false) {
                out.push(format!("! it is set by the bone {}, which neither it nor a figure it fits has: that fit does nothing", f.bone.trim()));
            }
        }
        out
    }
}

impl Models {
    /// Bone `bone` as the one piece `piece` is set by on body `body` (empty: the bone that moves most of the piece). None when one of them isn't
    /// loaded or the body has no such bone.
    pub fn seat(&self, piece: &str, body: &str, bone: &str) -> Option<Seat> {
        let (p, l) = (self.get(piece)?, self.get(body)?);
        let bone = if bone.trim().is_empty() { main_bone(p)? } else { bone.trim() };
        let name = l.model.joints.iter().map(|&j| &l.model.nodes[j].name).find(|n| n.eq_ignore_ascii_case(bone))?.clone();
        let (rest, from_joint) = rest_of(&p.model, &l.model, &name)?;
        Some(Seat { bone: name, rest, from_joint, height: l.height })
    }
}
