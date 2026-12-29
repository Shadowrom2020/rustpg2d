//! A piece moved, turned and sized on its bone in the model workshop: its definition's `ModelPart::fitted`, one entry for every body and one
//! for each body that has its own. Nothing here changes the piece's file. The numbers are the engine's (`Models::seat`, `PartFit::within`); the
//! gimbal is the clip editor's (`gimbal.rs`), whose handles come to a change of the definition here ([`Workspace::fit_grip`], [`Workspace::fit_gimbal`]).

use gfx::math::{Mat4, Quat, Vec3};
use rustpg_engine::defs::PartFit;

use crate::clipedit::{degrees, turn};
use crate::gimbal::{Act, Axes, Handle};
use crate::workspace::Workspace;

/// The least and the most a piece is sized.
pub const SIZES: (f32, f32) = (0.1, 5.0);

/// How a piece sits on a body now ([`Workspace::fit_now`]).
#[derive(Clone, Debug, PartialEq)]
pub struct FitNow {
    /// Its numbers about the bone asked for (`PartFit::bone`, named as the body has it).
    pub fit: PartFit,
    /// The body has an entry of its own; else what is shown is every body's.
    pub own: bool,
    /// Bodies with an entry of their own.
    pub others: usize,
}

/// A piece taken hold of by the gimbal: how it was, which every amount of the drag goes out from ([`Workspace::fit_gimbal`]).
#[derive(Clone, Debug)]
pub struct FitGrip {
    body: String,
    was: PartFit,
    /// The gimbal's axes in the bone's space.
    own: [Vec3; 3],
    /// The place the piece is turned about, in the model's space.
    pub place: Vec3,
    /// The gimbal's three axes in the model's space, each one long.
    pub toward: [Vec3; 3],
    /// The body's height in its own units.
    pub height: f32,
}

/// `fit` with its numbers rounded as they are written: a ten-thousandth of the height, a hundredth of a degree, a thousandth of the size. (No -0.)
fn tidy(fit: PartFit) -> PartFit {
    let round = |v: f32, by: f32| (v * by).round() / by + 0.0;
    PartFit { offset: fit.offset.map(|v| round(v, 1e4)), turn: fit.turn.map(|v| round(v, 100.0)), scale: round(fit.scale.clamp(SIZES.0, SIZES.1), 1000.0), ..fit }
}

impl Workspace {
    /// The bodies piece `id` can be looked at on, by id and name: those it lists, or every figure of the project when it lists none.
    pub fn piece_bodies(&self, id: &str) -> Vec<(String, String)> {
        let db = &self.project.db;
        let Some(part) = db.model(id).and_then(|m| m.part.as_ref()) else { return Vec::new() };
        if part.fits.is_empty() {
            // (Not a prop's model: a chest wears no hat.)
            let worn_by = |id: &str| db.model(id).is_some_and(|m| m.playable || !m.parts.is_empty()) || db.characters.iter().any(|c| c.appearance.model == id);
            return crate::looks::figures(db).into_iter().filter(|(b, _)| worn_by(b)).collect();
        }
        part.fits.iter().filter_map(|b| db.model(b)).filter(|m| m.part.is_none()).map(|m| (m.id.clone(), m.label().to_string())).collect()
    }

    /// How piece `id` sits on body `body`, in numbers about `bone` (None: the bone it is set by, or the one that moves most of it).
    pub fn fit_now(&self, id: &str, body: &str, bone: Option<&str>) -> Result<FitNow, String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        let part = def.part.as_ref().ok_or_else(|| format!("{id} is no piece: only what figures wear is moved on a bone"))?;
        let models = &self.assets.models;
        let fit = part.fit_on(body).cloned().unwrap_or_default();
        let missing = |bone: &str| if models.has(id) && models.has(body) { format!("{body} has no bone {bone}") } else { format!("{} isn't loaded", if models.has(id) { body } else { id }) };
        let seat = models.seat(id, body, &fit.bone).ok_or_else(|| missing(&fit.bone))?;
        let mut now = PartFit { bone: seat.bone.clone(), ..fit.clone() };
        if let Some(bone) = bone.filter(|b| !b.eq_ignore_ascii_case(&seat.bone)) {
            // The same place about another bone: from the one's space through the resting body's into the other's.
            let other = models.seat(id, body, bone).ok_or_else(|| missing(bone))?;
            let (_, r, t) = (other.rest.inverse() * seat.rest * fit.within(seat.height) * seat.rest.inverse() * other.rest).to_scale_rotation_translation();
            now = tidy(PartFit { bone: other.bone, offset: (t / other.height).to_array(), turn: degrees(r), ..now });
        }
        Ok(FitNow { fit: now, own: part.fitted.iter().any(|f| !f.body.is_empty() && f.body == body), others: part.fitted.iter().filter(|f| !f.body.is_empty() && f.body != body).count() })
    }

    /// Piece `id` sits as `fit` says on body `body`: in the body's own entry when it has one, else in every body's. One step.
    fn fit_put(&mut self, id: &str, body: &str, what: &str, fit: PartFit) -> Result<String, String> {
        let own = self.fit_now(id, body, None)?.own;
        let fit = PartFit { body: if own { body.to_string() } else { String::new() }, ..tidy(fit) };
        let name = self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        let on = if own { format!("on {body}") } else { "on every figure".to_string() };
        let said = fit.said();
        self.change_model(id, &format!("{name}: {what} {on}"), |d, _| {
            let Some(part) = &mut d.part else { return };
            // (Every body's as it was built is no entry; one body's is: the others may sit otherwise.)
            let keep = own || !fit.as_built();
            match part.fitted.iter().position(|f| f.body == fit.body) {
                Some(k) if keep => part.fitted[k] = fit,
                Some(k) => drop(part.fitted.remove(k)),
                None if keep => part.fitted.push(fit),
                None => {}
            }
        })?;
        Ok(said)
    }

    /// Piece `id` moved to `v` from where it was built, on body `body`: along `bone`'s axes, in parts of the body's height.
    pub fn fit_move(&mut self, id: &str, body: &str, bone: Option<&str>, v: [f32; 3]) -> Result<String, String> {
        if v.iter().any(|n| !n.is_finite() || n.abs() > 5.0) {
            return Err("three numbers, in parts of the body's height".into());
        }
        let fit = self.fit_now(id, body, bone)?.fit;
        self.fit_put(id, body, "moved", PartFit { offset: v, ..fit })
    }

    /// The same turned by `v` degrees about `bone`'s X, Y and Z.
    pub fn fit_turn(&mut self, id: &str, body: &str, bone: Option<&str>, v: [f32; 3]) -> Result<String, String> {
        if v.iter().any(|n| !n.is_finite()) {
            return Err("three numbers, in degrees".into());
        }
        let fit = self.fit_now(id, body, bone)?.fit;
        self.fit_put(id, body, "turned", PartFit { turn: v, ..fit })
    }

    /// The same made `size` times as large as it was built, about `bone`'s joint.
    pub fn fit_size(&mut self, id: &str, body: &str, bone: Option<&str>, size: f32) -> Result<String, String> {
        if !(SIZES.0..=SIZES.1).contains(&size) {
            return Err(format!("a size from {} to {} (1: as it was built)", SIZES.0, SIZES.1));
        }
        let fit = self.fit_now(id, body, bone)?.fit;
        self.fit_put(id, body, "sized", PartFit { scale: size, ..fit })
    }

    /// *Reset*: a body's own entry goes (it sits as on every other body again), without one every body's (it sits as it was built). One step.
    pub fn fit_reset(&mut self, id: &str, body: &str) -> Result<String, String> {
        let own = self.fit_now(id, body, None)?.own;
        let name = self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        let key = if own { body } else { "" };
        let label = if own { format!("{name}: on {body} as on every figure") } else { format!("{name}: as it was built") };
        let changed = self.change_model(id, &label, |d, _| d.part.iter_mut().for_each(|p| p.fitted.retain(|f| f.body != key)))?;
        Ok(if changed { label } else { "It sits as it was built".into() })
    }

    /// Whom the fit seen on body `body` is for: `only` this body, which gets an entry of its own as it sits now; or every body, which then sits as this
    /// one does (but for those with an entry of their own). One step.
    pub fn fit_scope(&mut self, id: &str, body: &str, only: bool) -> Result<String, String> {
        let now = self.fit_now(id, body, None)?;
        let name = self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        if now.own == only {
            return Ok(if only { format!("It is {body}'s own already") } else { "It is every figure's already".into() });
        }
        let label = if only { format!("{name}: fitted on {body} alone") } else { format!("{name}: fitted on every figure as on {body}") };
        self.change_model(id, &label, |d, _| {
            let Some(part) = &mut d.part else { return };
            let fit = part.fit_on(body).cloned().unwrap_or_default();
            if only {
                part.fitted.push(PartFit { body: body.to_string(), ..fit });
                return;
            }
            part.fitted.retain(|f| f.body != body && !f.body.is_empty());
            if !fit.as_built() {
                part.fitted.insert(0, PartFit { body: String::new(), ..fit });
            }
        })?;
        Ok(label)
    }

    /// Piece `id` on body `body` as it is, for the gimbal on `bone`, whose joint is at `joint` in the pose shown (`PosedJoint::place`): local axes are the
    /// piece's as it is turned, the parent's are the bone's.
    pub fn fit_grip(&self, id: &str, body: &str, bone: &str, axes: Axes, joint: Mat4) -> Result<FitGrip, String> {
        let was = self.fit_now(id, body, Some(bone))?.fit;
        let seat = self.assets.models.seat(id, body, bone).ok_or_else(|| format!("{body} has no bone {bone}"))?;
        let r = turn(was.turn);
        let own = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| if axes == Axes::Local { r * a } else { a });
        let frame = joint * seat.from_joint;
        let place = frame.transform_point3(Vec3::from(was.offset) * seat.height);
        Ok(FitGrip { body: body.to_string(), was, own, place, toward: own.map(|a| frame.transform_vector3(a).normalize_or_zero()), height: seat.height })
    }

    /// The piece of `grip` turned by `amount` degrees about the axis of `handle`, or moved so far along it (parts of the body's height), from how it was when
    /// it was taken hold of.
    pub fn fit_gimbal(&mut self, id: &str, grip: &FitGrip, handle: Handle, amount: f32) -> Result<String, String> {
        if !amount.is_finite() || handle.axis > 2 {
            return Err("a plain number".into());
        }
        let (axis, was) = (grip.own[handle.axis], grip.was.clone());
        let (what, fit) = match handle.act {
            Act::Turn => ("turned", PartFit { turn: degrees((Quat::from_axis_angle(axis.normalize(), amount.to_radians()) * turn(was.turn)).normalize()), ..was }),
            Act::Move => ("moved", PartFit { offset: (Vec3::from(was.offset) + axis * amount).to_array(), ..was }),
        };
        self.fit_put(id, &grip.body, what, fit)?;
        Ok(handle.said(amount))
    }

    /// The fit of piece `id` on `body` for scripts: ` on=BODY fit=own|every|none by=BONE moved=X,Y,Z turned=X,Y,Z size=N`.
    pub fn fit_status(&self, id: &str, body: &str, bone: Option<&str>) -> String {
        let any = self.project.db.model(id).and_then(|m| m.part.as_ref()).is_some_and(|p| p.fit_on(body).is_some());
        match self.fit_now(id, body, bone) {
            Ok(FitNow { fit, own, .. }) => {
                let ([a, b, c], [x, y, z]) = (fit.turn, fit.offset);
                format!(" on={body} fit={} by={} moved={x:.3},{y:.3},{z:.3} turned={a:.1},{b:.1},{c:.1} size={}", if own { "own" } else if any { "every" } else { "none" }, fit.bone, fit.scale)
            }
            Err(e) => format!(" on={body} fit=- ({e})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::{ModelDef, ModelPart};
    use rustpg_engine::render::model::{ClipOf, Models};

    /// A project with two bodies of two bones and a hat for both, all read from the engine's small model.
    fn hats(tag: &str) -> (Workspace, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-partfit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        crate::files::config_dir_here(Some(dir.join("cfg")));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures/model_two_bones.glb"), dir.join("models/m.glb")).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        for id in ["tall", "short"] {
            ws.project.db.models.push(ModelDef { playable: true, ..ModelDef::new(id, "models/m.glb") });
        }
        ws.project.db.models.push(ModelDef { part: Some(ModelPart { slot: "headwear".into(), fits: vec!["tall".into(), "short".into()], ..Default::default() }), ..ModelDef::new("hat", "models/m.glb") });
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        (ws, dir)
    }

    fn entries(ws: &Workspace) -> Vec<PartFit> {
        ws.project.db.model("hat").unwrap().part.as_ref().unwrap().fitted.clone()
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        Vec3::from(a).abs_diff_eq(Vec3::from(b), 2e-2)
    }

    #[test]
    fn a_piece_is_fitted_for_every_body_or_for_one_step_by_step() {
        let (mut ws, dir) = hats("steps");
        let bone = ws.fit_now("hat", "tall", None).unwrap().fit.bone;
        assert_eq!(ws.piece_bodies("hat").len(), 2);
        assert!(ws.fit_status("hat", "tall", None).contains(&format!(" on=tall fit=none by={bone} moved=0.000,0.000,0.000 ")));
        ws.fit_move("hat", "tall", None, [0.0, 0.02, 0.0]).unwrap();
        ws.history_frame(None);
        ws.fit_size("hat", "tall", None, 1.1).unwrap();
        ws.history_frame(None);
        assert_eq!(entries(&ws), [PartFit { bone: bone.clone(), offset: [0.0, 0.02, 0.0], scale: 1.1, ..Default::default() }]);
        assert!(ws.fit_status("hat", "short", None).contains(" fit=every "), "both bodies have it");
        // The short one its own; the tall one's stays.
        ws.fit_scope("hat", "short", true).unwrap();
        ws.history_frame(None);
        ws.fit_turn("hat", "short", None, [0.0, 10.0, 0.0]).unwrap();
        ws.history_frame(None);
        assert_eq!(entries(&ws).len(), 2);
        assert!(ws.fit_now("hat", "tall", None).unwrap().fit.turn == [0.0; 3] && ws.fit_now("hat", "short", None).unwrap().fit.turn == [0.0, 10.0, 0.0]);
        // Each was one step of the history, and the loaded model follows it back.
        ws.run_line("edit.undo").unwrap();
        assert_eq!(ws.fit_now("hat", "short", None).unwrap().fit.turn, [0.0; 3]);
        assert_eq!(ws.assets.models.def("hat").unwrap().part.as_ref().unwrap().fitted, entries(&ws));
        ws.run_line("edit.redo").unwrap();
        // Given to every body; a reset leaves the file as it was.
        ws.fit_scope("hat", "short", false).unwrap();
        ws.history_frame(None);
        assert!(entries(&ws).len() == 1 && ws.fit_now("hat", "tall", None).unwrap().fit.turn == [0.0, 10.0, 0.0]);
        ws.fit_reset("hat", "tall").unwrap();
        ws.history_frame(None);
        assert!(entries(&ws).is_empty());
        assert!(ws.fit_size("hat", "tall", None, 0.0).is_err() && ws.fit_move("hat", "tall", None, [f32::NAN; 3]).is_err());
        assert!(ws.fit_now("tall", "tall", None).unwrap_err().contains("no piece") && ws.fit_now("hat", "tall", Some("Tail")).unwrap_err().contains("no bone Tail"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_renamed_body_keeps_its_fit() {
        let (mut ws, dir) = hats("renamed");
        ws.fit_scope("hat", "short", true).unwrap();
        ws.fit_size("hat", "short", None, 1.2).unwrap();
        ws.history_frame(None);
        ws.rename_id(rustpg_engine::refactor::RefKind::Model, "short", "small");
        assert_eq!(entries(&ws)[0].body, "small");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The gimbal moves the piece along the axis it shows and no other, turns it about it, in a pose too; said about another bone the piece sits the same.
    #[test]
    fn the_gimbal_fits_a_piece_along_its_axes() {
        let (mut ws, dir) = hats("gimbal");
        ws.fit_turn("hat", "tall", Some("Root"), [30.0, 0.0, 0.0]).unwrap();
        ws.fit_move("hat", "tall", Some("Root"), [0.1, 0.0, 0.0]).unwrap();
        let joint = |ws: &Workspace, bone: &str| {
            let look = rustpg_engine::defs::Appearance { model: "tall".into(), ..Default::default() };
            let pose = ws.assets.models.clip_pose(&ws.project.db, &look, ClipOf::Named("bend"), 0.5).unwrap();
            let place = pose.joints.iter().find(|j| j.name == bone).unwrap().place;
            place
        };
        for bone in ["Root", "Upper"] {
            for axes in [Axes::Local, Axes::Parent] {
                for axis in 0..3 {
                    let was = ws.fit_grip("hat", "tall", bone, axes, joint(&ws, bone)).unwrap();
                    ws.fit_gimbal("hat", &was, Handle { act: Act::Move, axis }, 0.05).unwrap();
                    let now = ws.fit_grip("hat", "tall", bone, axes, joint(&ws, bone)).unwrap();
                    assert!((now.place - was.place - was.toward[axis] * 0.05 * was.height).length() < 2e-3 * was.height, "{bone} {axes:?} {axis}");
                    ws.fit_gimbal("hat", &was, Handle { act: Act::Turn, axis }, 25.0).unwrap();
                    let now = ws.fit_grip("hat", "tall", bone, Axes::Local, joint(&ws, bone)).unwrap();
                    let from = ws.fit_now("hat", "tall", Some(bone)).unwrap().fit;
                    assert!((now.place - was.place).length() < 2e-3 * was.height && now.toward.iter().all(|a| a.is_finite()), "turned where it is: {from:?}");
                    if axes == Axes::Local {
                        assert!(now.toward[axis].abs_diff_eq(was.toward[axis], 2e-3), "about its own axis: {bone} {axis}");
                    }
                    ws.fit_gimbal("hat", &was, Handle { act: Act::Move, axis }, 0.0).unwrap();
                }
            }
        }
        // (There and back about the other bone.)
        let root = ws.fit_now("hat", "tall", Some("Root")).unwrap().fit;
        let upper = ws.fit_now("hat", "tall", Some("Upper")).unwrap().fit;
        ws.fit_move("hat", "tall", Some("Upper"), upper.offset).unwrap();
        let back = ws.fit_now("hat", "tall", Some("Root")).unwrap().fit;
        assert!(close(root.offset, back.offset) && close(root.turn, back.turn), "{root:?} {back:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
