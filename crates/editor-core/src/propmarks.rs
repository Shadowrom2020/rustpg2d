//! What is dragged on a prop's model in its workshop's 3D view, without a window: the marks of its hitbox, the spots it is used and
//! worked at from, its light and how tall its model is ([`Mark`]), where each stands on the model ([`place`]), and what a drag in the
//! picture comes to in the definition's own fields ([`dragged`], [`moved`]). The same set by numbers is on [`Workspace`]
//! (`prop_hitbox`, `prop_spot`, `prop_light`, `prop_anchor`): each one step of the history.
//!
//! The space is the prop's, in world pixels: x to the east, y up, z to the south, its origin where the model stands: the middle of the
//! hitbox on the ground. The fields count from the prop's place instead, the middle of the hitbox's front (south) edge.

use gfx::math::{vec2, vec3, Vec2, Vec3};
use rustpg_engine::defs::{LightSpec, PropDef};
use rustpg_engine::entity::Facing;
use rustpg_engine::events::TriggerOn;
use rustpg_engine::light::Light;

use crate::Workspace;

/// A hitbox is this small to this large a side (world pixels).
const HITBOX: (f32, f32) = (2.0, 1024.0);
/// So far from the prop's place a spot, a light or a picture's foot lies at most, each way: 16 tiles.
const FAR: f32 = 512.0;
/// A light's reach (tiles).
const REACH: (f32, f32) = (0.25, 30.0);
/// A model's height (`Workspace::model_height`).
const HEIGHT: (f32, f32) = (4.0, 1024.0);
/// An axis seen shorter than this part of its length points at the viewer: a drag doesn't go along it.
const SHORT: f32 = 0.2;
/// Two axes seen nearer to one line than this (the sine between them) are dragged one at a time.
const ONE_LINE: f32 = 0.2;

/// One of the marks on the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A side or a corner of the hitbox: -1 west, 0, 1 east; -1 north, 0, 1 south.
    Hitbox(i8, i8),
    /// The top of the model over its middle: how tall it is shown.
    Height,
    /// Where someone using it stands, sits or lies.
    UseSpot,
    /// Where someone working at it stands.
    WorkSpot,
    /// Where its light shines from.
    Light,
    /// How far its light reaches, on the ground.
    Reach,
    /// The prop's place: what a map puts on a spot. For a model it follows from the hitbox and is only shown.
    Anchor,
}

impl Mark {
    pub const ALL: [Mark; 14] = [
        Mark::Hitbox(0, -1),
        Mark::Hitbox(1, 0),
        Mark::Hitbox(0, 1),
        Mark::Hitbox(-1, 0),
        Mark::Hitbox(1, -1),
        Mark::Hitbox(1, 1),
        Mark::Hitbox(-1, 1),
        Mark::Hitbox(-1, -1),
        Mark::Anchor,
        Mark::Height,
        Mark::UseSpot,
        Mark::WorkSpot,
        Mark::Reach,
        Mark::Light,
    ];

    /// The name its control has.
    pub fn name(self) -> &'static str {
        match self {
            Mark::Hitbox(0, -1) => "Hitbox: north side",
            Mark::Hitbox(0, _) => "Hitbox: south side",
            Mark::Hitbox(1, 0) => "Hitbox: east side",
            Mark::Hitbox(_, 0) => "Hitbox: west side",
            Mark::Hitbox(1, -1) => "Hitbox: north-east corner",
            Mark::Hitbox(1, _) => "Hitbox: south-east corner",
            Mark::Hitbox(_, -1) => "Hitbox: north-west corner",
            Mark::Hitbox(..) => "Hitbox: south-west corner",
            Mark::Height => "Model height",
            Mark::UseSpot => "Use spot",
            Mark::WorkSpot => "Work spot",
            Mark::Light => "Light",
            Mark::Reach => "Light reach",
            Mark::Anchor => "Anchor",
        }
    }

    /// What stands on it in the picture ("" for a corner: a small square).
    pub fn tag(self) -> &'static str {
        match self {
            Mark::Hitbox(0, -1) => "N",
            Mark::Hitbox(0, _) => "S",
            Mark::Hitbox(1, 0) => "E",
            Mark::Hitbox(_, 0) => "W",
            Mark::Hitbox(..) => "",
            Mark::Height => "Height",
            Mark::UseSpot => "Use",
            Mark::WorkSpot => "Work",
            Mark::Light => "Light",
            Mark::Reach => "Reach",
            Mark::Anchor => "Anchor",
        }
    }

    /// Its name for scripts.
    pub fn word(self) -> &'static str {
        match self {
            Mark::Hitbox(0, -1) => "n",
            Mark::Hitbox(0, _) => "s",
            Mark::Hitbox(1, 0) => "e",
            Mark::Hitbox(_, 0) => "w",
            Mark::Hitbox(1, -1) => "ne",
            Mark::Hitbox(1, _) => "se",
            Mark::Hitbox(_, -1) => "nw",
            Mark::Hitbox(..) => "sw",
            Mark::Height => "height",
            Mark::UseSpot => "usespot",
            Mark::WorkSpot => "workspot",
            Mark::Light => "light",
            Mark::Reach => "reach",
            Mark::Anchor => "anchor",
        }
    }

    pub fn named(word: &str) -> Option<Mark> {
        Mark::ALL.into_iter().find(|m| m.word() == word)
    }

    /// The two ways it is dragged, in the prop's space: a hitbox's outwards.
    fn ways(self) -> [Vec3; 2] {
        match self {
            Mark::Hitbox(x, z) => [Vec3::X * x as f32, Vec3::Z * z as f32],
            Mark::Height => [Vec3::ZERO, Vec3::Y],
            Mark::UseSpot | Mark::WorkSpot => [Vec3::X, Vec3::Z],
            Mark::Light => [Vec3::X, Vec3::Y],
            Mark::Reach => [Vec3::X, Vec3::ZERO],
            Mark::Anchor => [Vec3::ZERO; 2],
        }
    }
}

/// What of a prop isn't in its definition: the state looked at (0 = the first), where the engine puts a light without a place of its own
/// (`Assets::prop_lift`), how tall the model of that state is (None: it has none), a tile's side.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub state: usize,
    pub lift: f32,
    pub tall: Option<f32>,
    pub ts: f32,
}

/// The prop's place in its space: the middle of the hitbox's front edge.
fn feet(def: &PropDef) -> Vec3 {
    vec3(0.0, 0.0, def.hitbox[1] / 2.0)
}

/// `offset` pixels to the east and to the south of the prop's place.
fn beside(def: &PropDef, offset: [f32; 2]) -> Vec3 {
    feet(def) + vec3(offset[0], 0.0, offset[1])
}

/// The light of state `state` to change it.
pub fn light_mut(def: &mut PropDef, state: usize) -> Option<&mut LightSpec> {
    match state.checked_sub(1) {
        None => def.light.as_mut(),
        Some(i) => def.states.get_mut(i).and_then(|s| s.light.as_mut()),
    }
}

/// Where mark `m` is in the prop's space; None when the prop hasn't got it in the state shown.
///
/// A light as the game has it (`Light::of`): an offset to the north is how high it shines over the prop's front edge, one to the south
/// lies low on the ground there.
pub fn place(def: &PropDef, s: &Shown, m: Mark) -> Option<Vec3> {
    let light = || def.state_light(s.state).map(|l| Light::of(vec2(0.0, 0.0), s.lift, l));
    match m {
        Mark::Hitbox(x, z) => Some(vec3(x as f32 * def.hitbox[0], 0.0, z as f32 * def.hitbox[1]) / 2.0),
        Mark::Height => s.tall.map(|h| Vec3::Y * h),
        Mark::UseSpot => def.use_spot.as_ref().map(|u| beside(def, u.offset)),
        Mark::WorkSpot => def.work_spot.as_ref().map(|u| beside(def, u.offset)),
        Mark::Light => light().map(|l| if l.pos.y < 0.0 { beside(def, [l.under.x, 0.0]) + Vec3::Y * l.height } else { beside(def, l.pos.to_array()) }),
        Mark::Reach => light().map(|l| circle(def, &l) + Vec3::X * l.spec.radius * s.ts),
        Mark::Anchor => Some(feet(def)),
    }
}

/// The middle of the circle the light of the state shown lies on the ground in.
pub fn light_circle(def: &PropDef, s: &Shown) -> Option<Vec3> {
    def.state_light(s.state).map(|l| circle(def, &Light::of(vec2(0.0, 0.0), s.lift, l)))
}

fn circle(def: &PropDef, l: &Light) -> Vec3 {
    beside(def, l.pos.to_array())
}

/// Whether someone uses the prop from beside it: it does something, and has no spot of its own to sit, lie or stand at. The game derives where they stand: on
/// any free tile beside it, facing it.
pub fn used_from_beside(def: &PropDef) -> bool {
    let used = def.triggers.iter().any(|t| matches!(t.on, TriggerOn::Interact | TriggerOn::UseItem { .. }));
    def.use_spot.is_none() && (used || def.container.is_some() || def.lock.is_some() || def.door || def.gather.is_some() || def.plot || def.interactive || def.climb || def.counter)
}

fn snapped(v: f32, step: f32) -> f32 {
    // (No -0.)
    (v / step).round() * step + 0.0
}

/// How far a drag by `d` in the picture goes along the two ways, seen through `seen` (a way of the space -> the picture; the view has no
/// perspective). A way that points at the viewer isn't dragged along; two that lie on one line there, only the longer.
fn along(d: Vec2, ways: [Vec3; 2], seen: &impl Fn(Vec3) -> Vec2) -> [f32; 2] {
    // (As `Gimbal::seen`: the squares of three arrows at right angles sum up to two.)
    let scale = ([Vec3::X, Vec3::Y, Vec3::Z].map(|a| seen(a).length_squared()).iter().sum::<f32>() / 2.0).sqrt().max(1e-6);
    let v = ways.map(|w| if w == Vec3::ZERO { Vec2::ZERO } else { seen(w) });
    let len = v.map(|v| v.length());
    let usable = len.map(|l| l >= SHORT * scale);
    let one = |k: usize| d.dot(v[k]) / len[k].powi(2);
    let cross = v[0].perp_dot(v[1]);
    match usable {
        [true, true] if cross.abs() >= ONE_LINE * len[0] * len[1] => [d.perp_dot(v[1]) / cross, v[0].perp_dot(d) / cross],
        [true, true] if len[0] >= len[1] => [one(0), 0.0],
        [true, false] => [one(0), 0.0],
        [_, true] => [0.0, one(1)],
        _ => [0.0; 2],
    }
}

/// `def` with mark `m` moved `by` world pixels along its two ways: a side or a corner of the hitbox outwards to the side and to the front or
/// back (the model stays on its middle, so the other side goes as far the other way), a spot to the east and south, a light to the east and
/// up, a reach out. In steps of four pixels (a quarter of a tile for a reach), `fine`: whole pixels. None for what isn't the definition's
/// ([`Mark::Height`]: [`height_moved`]; [`Mark::Anchor`]).
pub fn moved(def: &PropDef, s: &Shown, m: Mark, by: [f32; 2], fine: bool) -> Option<PropDef> {
    if !by.iter().all(|v| v.is_finite()) {
        return None;
    }
    // (What the arithmetic of a drag leaves over is no move.)
    let by = by.map(|v| if v.abs() < 1e-3 { 0.0 } else { v });
    let mut new = def.clone();
    let step = if fine { 1.0 } else { 4.0 };
    // (What isn't moved keeps its number, also one between two steps.)
    let to = |was: f32, by: f32, step: f32| if by == 0.0 { was } else { snapped(was + by, step) };
    let far = |was: [f32; 2], by: [f32; 2]| [0, 1].map(|k| to(was[k], by[k], step).clamp(-FAR, FAR));
    match m {
        Mark::Hitbox(x, z) => {
            for (k, used) in [x != 0, z != 0].into_iter().enumerate() {
                if used {
                    new.hitbox[k] = to(def.hitbox[k], 2.0 * by[k], step).clamp(HITBOX.0, HITBOX.1);
                }
            }
        }
        Mark::UseSpot => new.use_spot.as_mut().map(|u| u.offset = far(u.offset, by))?,
        Mark::WorkSpot => new.work_spot.as_mut().map(|u| u.offset = far(u.offset, by))?,
        Mark::Light if by == [0.0; 2] => def.state_light(s.state).map(|_| ())?,
        Mark::Light => light_mut(&mut new, s.state).map(|l| l.offset = Some(far(l.offset_or(s.lift), [by[0], -by[1]])))?,
        Mark::Reach => light_mut(&mut new, s.state).map(|l| l.radius = to(l.radius, by[0] / s.ts, if fine { 0.05 } else { 0.25 }).clamp(REACH.0, REACH.1))?,
        Mark::Height | Mark::Anchor => return None,
    }
    Some(new)
}

/// What a drag of mark `m` by `d` in the picture comes to, from how the prop was when it was taken hold of ([`moved`]).
pub fn dragged(def: &PropDef, s: &Shown, m: Mark, d: Vec2, seen: impl Fn(Vec3) -> Vec2, fine: bool) -> Option<PropDef> {
    let mut by = along(d, m.ways(), &seen);
    if let (Mark::Light, Some(l)) = (m, def.state_light(s.state)) {
        // A light goes up and down over the prop's front edge; under the ground it would go on along it, to the south.
        let up = (-l.offset_or(s.lift)[1]).max(0.0);
        let south = l.offset_or(s.lift)[1].max(0.0);
        // (Where it was, seen from the foot of the front edge.)
        let from = d + seen(Vec3::Y * up + Vec3::Z * south);
        let high = along(from, [Vec3::X, Vec3::Y], &seen);
        let seen_level = along(seen(Vec3::Y), [Vec3::ZERO, Vec3::Y], &seen)[1] == 0.0;
        by = if high[1] > 0.0 && !(seen_level && south > 0.0) {
            [high[0], high[1] - up + south]
        } else if seen_level && south == 0.0 {
            // (Straight from above its height can't be seen: it stays.)
            [high[0], 0.0]
        } else {
            let low = along(from, [Vec3::X, Vec3::Z], &seen);
            [low[0], south - up - low[1].max(0.0)]
        };
    }
    moved(def, s, m, by, fine)
}

/// How tall a model `was` is after a drag of its top by `d` in the picture: in steps of two pixels, `fine`: of half a pixel.
pub fn height_dragged(was: f32, d: Vec2, seen: impl Fn(Vec3) -> Vec2, fine: bool) -> f32 {
    let by = along(d, Mark::Height.ways(), &seen)[1];
    if by == 0.0 { was } else { snapped(was + by, if fine { 0.5 } else { 2.0 }).clamp(HEIGHT.0, HEIGHT.1) }
}

/// Where a map puts the prop, in a sentence: its anchor, and how its placed copies stand and turn.
pub fn anchor_said(def: &PropDef) -> String {
    let way = if !def.turns() {
        "placed anywhere, only mirrored".to_string()
    } else if def.snap > 0 {
        format!("placed on a grid of {} px, turned in quarters", def.snap)
    } else if def.keeps_grid() {
        "placed on the tiles, turned in quarters".to_string()
    } else {
        "placed anywhere, turned by any angle".to_string()
    };
    format!("The middle of the hitbox's front edge, {} px south of the model's middle; {way}", def.hitbox[1] / 2.0)
}

fn label(def: &PropDef) -> &str {
    if def.name.is_empty() { &def.id } else { &def.name }
}

fn plain(v: &[f32]) -> Result<(), String> {
    if v.iter().all(|v| v.is_finite()) { Ok(()) } else { Err("plain numbers".into()) }
}

impl Workspace {
    fn prop_there(&self, id: &str) -> Result<PropDef, String> {
        self.project.db.prop(id).cloned().ok_or_else(|| format!("there is no prop \"{id}\""))
    }

    /// Prop `id` becomes `new`: a step of the history, none when it is so already.
    pub fn put_prop(&mut self, id: &str, new: PropDef) -> bool {
        let Some(pos) = self.project.db.props.iter().position(|p| p.id == id) else { return false };
        if self.project.db.props[pos] == new {
            return false;
        }
        self.begin(&format!("Change the prop {}", label(&self.project.db.props[pos])));
        self.project.db.props[pos] = new;
        self.stale = true;
        true
    }

    /// The hitbox of prop `id` made `w` wide and `d` deep (world pixels, 2 to 1024).
    pub fn prop_hitbox(&mut self, id: &str, w: f32, d: f32) -> Result<String, String> {
        plain(&[w, d])?;
        let mut new = self.prop_there(id)?;
        new.hitbox = [w, d].map(|v| v.clamp(HITBOX.0, HITBOX.1));
        let said = format!("{}: the hitbox is {} x {} px", label(&new), new.hitbox[0], new.hitbox[1]);
        self.put_prop(id, new);
        Ok(said)
    }

    /// The spot prop `id` is used from (`work`: worked at from) put `at` pixels to the east and south of its place, looking `facing` (None: as before).
    /// Which props have one, and how it is used, is the form's.
    pub fn prop_spot(&mut self, id: &str, work: bool, at: [f32; 2], facing: Option<Facing>) -> Result<String, String> {
        plain(&at)?;
        let mut new = self.prop_there(id)?;
        let name = label(&new).to_string();
        let none = format!("{name} has no spot to {} at: it is added in the form below", if work { "work" } else { "sit, lie or stand" });
        let spot = if work { new.work_spot.as_mut().map(|s| (&mut s.offset, &mut s.facing)) } else { new.use_spot.as_mut().map(|s| (&mut s.offset, &mut s.facing)) };
        let (offset, looks) = spot.ok_or(none)?;
        (*offset, *looks) = (at.map(|v| v.clamp(-FAR, FAR)), facing.unwrap_or(*looks));
        let said = format!("{name}: {} from {}, {} px, looking {}", if work { "worked at" } else { "used" }, offset[0], offset[1], format!("{looks:?}").to_lowercase());
        self.put_prop(id, new);
        Ok(said)
    }

    /// The light of prop `id` in state `state` (0 = the first): `at` pixels to the east and south of its place (to the north: as high over its front edge;
    /// None: where the engine puts it), reaching `reach` tiles (None: as before).
    pub fn prop_light(&mut self, id: &str, state: usize, at: Option<[f32; 2]>, reach: Option<f32>) -> Result<String, String> {
        plain(&at.unwrap_or_default())?;
        plain(&[reach.unwrap_or_default()])?;
        let mut new = self.prop_there(id)?;
        let name = label(&new).to_string();
        let none = format!("{name} gives no light in this state: it is added in the form below");
        let l = light_mut(&mut new, state).ok_or(none)?;
        l.offset = at.map(|a| a.map(|v| v.clamp(-FAR, FAR)));
        l.radius = reach.map_or(l.radius, |r| r.clamp(REACH.0, REACH.1));
        let said = format!("{name}: its light {}, reaching {} tiles", l.offset.map_or("where the engine puts it".to_string(), |[x, y]| format!("at {x}, {y} px")), l.radius);
        self.put_prop(id, new);
        Ok(said)
    }

    /// Where the picture of prop `id` stands from its place (`PropDef::picture_offset`). A model has no such field: it stands on the middle of the hitbox.
    pub fn prop_anchor(&mut self, id: &str, at: [f32; 2]) -> Result<String, String> {
        plain(&at)?;
        let mut new = self.prop_there(id)?;
        if new.turns() {
            return Err(format!("{}: a model's anchor isn't set, it follows from the hitbox. {}. Where a copy stands and how it is turned is set on the map", label(&new), anchor_said(&new)));
        }
        new.picture_offset = at.map(|v| v.clamp(-FAR, FAR));
        let said = format!("{}: its picture stands {}, {} px from its place", label(&new), new.picture_offset[0], new.picture_offset[1]);
        self.put_prop(id, new);
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::{ModelDef, PropState, UseSpot, WorkSpot};
    use rustpg_engine::render::model::Orbit;

    const SEEN: Shown = Shown { state: 0, lift: 40.0, tall: Some(48.0), ts: 32.0 };

    fn lamp() -> PropDef {
        PropDef {
            model: "lamp_3d".into(),
            hitbox: [24.0, 16.0],
            light: Some(LightSpec::torch(3.0)),
            use_spot: Some(UseSpot { offset: [0.0, 12.0], ..Default::default() }),
            work_spot: Some(WorkSpot { offset: [-20.0, 0.0], facing: Facing::Right }),
            states: vec![PropState { name: "out".into(), texture: Default::default(), solid: false, light: None, model: String::new(), hours: None }],
            ..PropDef::fresh("lamp")
        }
    }

    /// A project whose prop `lamp` is [`lamp`].
    fn project(tag: &str) -> (Workspace, std::path::PathBuf) {
        let dir = rustpg_engine::paths::test_scratch(&format!("propmarks-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        crate::files::config_dir_here(Some(dir.join("cfg")));
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.models.push(ModelDef::new("lamp_3d", "models/none.glb"));
        ws.project.db.props.push(lamp());
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.history_frame(None);
        (ws, dir)
    }

    /// The view `orbit` as a drag sees it.
    fn view(orbit: Orbit) -> impl Fn(Vec3) -> Vec2 {
        let size = vec2(600.0, 400.0);
        let m = orbit.matrix(Vec3::ZERO, 60.0, size);
        let to = move |p: Vec3| {
            let q = m.project_point3(p);
            vec2((q.x + 1.0) / 2.0 * size.x, (1.0 - q.y) / 2.0 * size.y)
        };
        move |w| to(w) - to(Vec3::ZERO)
    }

    #[test]
    fn a_mark_dragged_is_where_the_pointer_is_from_every_side() {
        let def = lamp();
        for orbit in [Orbit::default(), Orbit { yaw: 200.0, elevation: 60.0, ..Default::default() }, Orbit { yaw: -70.0, elevation: 20.0, zoom: 2.0, ..Default::default() }] {
            let seen = view(orbit);
            for m in Mark::ALL.into_iter().filter(|m| !matches!(m, Mark::Height | Mark::Anchor)) {
                // (A place it can be dragged to: four pixels a step along both its ways.)
                let [a, b] = m.ways();
                let d = seen(a * 16.0 + b * 16.0);
                let new = dragged(&def, &SEEN, m, d, &seen, false).unwrap();
                let (was, now) = (place(&def, &SEEN, m).unwrap(), place(&new, &SEEN, m).unwrap());
                assert!((now - was).abs_diff_eq(a * 16.0 + b * 16.0, 0.05), "{m:?} at {orbit:?}: {was} -> {now}");
                assert_eq!(moved(&def, &SEEN, m, [16.0, 16.0], false).unwrap(), new, "{m:?}: the same by numbers");
            }
        }
    }

    #[test]
    fn the_hitbox_grows_on_both_sides_of_the_model_and_no_further_than_it_may() {
        let def = lamp();
        let seen = view(Orbit { yaw: 0.0, elevation: 90.0, ..Default::default() });
        let by = |m, x: f32, z: f32, fine| dragged(&def, &SEEN, m, seen(vec3(x, 0.0, z)), &seen, fine).unwrap().hitbox;
        assert_eq!(by(Mark::Hitbox(1, 0), 8.0, 30.0, false), [40.0, 16.0], "a side leaves the depth");
        assert_eq!(by(Mark::Hitbox(-1, -1), -8.0, -4.0, false), [40.0, 24.0]);
        assert_eq!(by(Mark::Hitbox(0, 1), 0.0, -100.0, false), [24.0, 2.0], "never turned inside out");
        assert_eq!(by(Mark::Hitbox(1, 0), 4000.0, 0.0, false), [1024.0, 16.0]);
        assert_eq!((by(Mark::Hitbox(1, 0), 1.6, 0.0, false), by(Mark::Hitbox(1, 0), 1.6, 0.0, true)), ([28.0, 16.0], [27.0, 16.0]), "steps of four, finely of one");
        // Level from the front its depth can't be seen, so it isn't dragged; its width is.
        let level = view(Orbit { yaw: 0.0, elevation: 0.0, ..Default::default() });
        assert_eq!(dragged(&def, &SEEN, Mark::Hitbox(1, 1), vec2(40.0, 40.0), &level, true).unwrap().hitbox[1], 16.0);
        assert!(moved(&def, &SEEN, Mark::Hitbox(1, 0), [f32::NAN, 0.0], false).is_none());
    }

    #[test]
    fn a_light_goes_up_over_the_front_edge_and_low_to_the_south_of_it() {
        let def = lamp();
        let own = |d: &PropDef| d.light.as_ref().unwrap().offset;
        assert_eq!(place(&def, &SEEN, Mark::Light), Some(vec3(0.0, 40.0, 8.0)), "where the engine puts it: over the front edge");
        assert_eq!(light_circle(&def, &SEEN), Some(vec3(0.0, 0.0, -32.0)), "its circle as far north as it is high");
        let seen = view(Orbit::default());
        let up = dragged(&def, &SEEN, Mark::Light, seen(vec3(8.0, 12.0, 0.0)), &seen, false).unwrap();
        assert_eq!((own(&up), place(&up, &SEEN, Mark::Light)), (Some([8.0, -52.0]), Some(vec3(8.0, 52.0, 8.0))));
        // Down to the ground and on along it.
        let low = dragged(&def, &SEEN, Mark::Light, seen(vec3(0.0, -40.0, 12.0)), &seen, false).unwrap();
        assert_eq!((own(&low), place(&low, &SEEN, Mark::Light)), (Some([0.0, 12.0]), Some(vec3(0.0, 0.0, 20.0))));
        let back = dragged(&low, &SEEN, Mark::Light, seen(vec3(4.0, 20.0, -12.0)), &seen, false).unwrap();
        assert_eq!(own(&back), Some([4.0, -20.0]));
        // Straight from above only what is seen changes: to the side; one on the ground also to the south.
        let above = view(Orbit { yaw: 0.0, elevation: 90.0, ..Default::default() });
        assert_eq!(own(&dragged(&def, &SEEN, Mark::Light, above(vec3(8.0, 0.0, 8.0)), &above, false).unwrap()), Some([8.0, -40.0]));
        assert_eq!(own(&dragged(&low, &SEEN, Mark::Light, above(vec3(8.0, 0.0, 8.0)), &above, false).unwrap()), Some([8.0, 20.0]));
        // Not moved, it stays where the engine puts it.
        assert_eq!(dragged(&def, &SEEN, Mark::Light, Vec2::ZERO, &seen, false).unwrap(), def);
        let reach = dragged(&def, &SEEN, Mark::Reach, seen(vec3(30.0, 0.0, 0.0)), &seen, false).unwrap();
        assert_eq!((reach.light.as_ref().unwrap().radius, own(&reach)), (4.0, None));
        // A state without a light has none to drag.
        let out = Shown { state: 1, ..SEEN };
        assert!(place(&def, &out, Mark::Light).is_none() && place(&def, &out, Mark::Reach).is_none() && moved(&def, &out, Mark::Light, [4.0, 0.0], false).is_none());
        assert_eq!(height_dragged(48.0, seen(Vec3::Y * 9.0), &seen, false), 58.0);
    }

    #[test]
    fn each_number_is_one_step_and_taken_back() {
        let (mut ws, dir) = project("steps");
        let now = |ws: &Workspace| ws.project.db.prop("lamp").unwrap().clone();
        let step = |ws: &mut Workspace, r: Result<String, String>| {
            ws.history_frame(None);
            r.unwrap()
        };
        let r = ws.prop_hitbox("lamp", 40.0, 0.5);
        assert!(step(&mut ws, r).ends_with("the hitbox is 40 x 2 px"));
        let r = ws.prop_spot("lamp", false, [4.0, 900.0], Some(Facing::Up));
        step(&mut ws, r);
        let r = ws.prop_spot("lamp", true, [-24.0, 2.0], None);
        step(&mut ws, r);
        let r = ws.prop_light("lamp", 0, Some([6.0, -30.0]), Some(99.0));
        step(&mut ws, r);
        let d = now(&ws);
        assert_eq!((d.hitbox, d.use_spot.as_ref().map(|s| (s.offset, s.facing)), d.work_spot.as_ref().map(|s| (s.offset, s.facing))), ([40.0, 2.0], Some(([4.0, 512.0], Facing::Up)), Some(([-24.0, 2.0], Facing::Right))));
        assert_eq!(d.light.as_ref().map(|l| (l.offset, l.radius)), Some((Some([6.0, -30.0]), 30.0)));
        assert_eq!(ws.timeline.done.len(), 4);
        // The same again is no step.
        let r = ws.prop_hitbox("lamp", 40.0, 2.0);
        step(&mut ws, r);
        assert_eq!(ws.timeline.done.len(), 4);
        for _ in 0..4 {
            ws.undo().unwrap();
        }
        assert_eq!(now(&ws), lamp());
        // What can't be is said, and changes nothing.
        assert!(ws.prop_light("lamp", 1, None, None).unwrap_err().contains("gives no light"));
        assert!(ws.prop_hitbox("lamp", f32::NAN, 2.0).is_err() && ws.prop_hitbox("none", 2.0, 2.0).is_err());
        assert!(ws.prop_anchor("lamp", [2.0, 0.0]).unwrap_err().contains("follows from the hitbox"));
        ws.history_frame(None);
        assert_eq!(now(&ws), lamp());
        // A picture's foot is a field.
        let pos = ws.project.db.props.iter().position(|p| p.id == "lamp").unwrap();
        ws.project.db.props[pos].model.clear();
        ws.prop_anchor("lamp", [2.0, -3.0]).unwrap();
        assert_eq!(now(&ws).picture_offset, [2.0, -3.0]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_anchor_and_the_spot_beside_it_are_derived() {
        let mut chest = PropDef { model: "c".into(), hitbox: [28.0, 16.0], interactive: true, ..PropDef::fresh("chest") };
        assert!(used_from_beside(&chest) && !used_from_beside(&lamp()) && !used_from_beside(&PropDef::fresh("rock")));
        assert_eq!(place(&chest, &SEEN, Mark::Anchor), Some(vec3(0.0, 0.0, 8.0)));
        assert!(anchor_said(&chest).ends_with("8 px south of the model's middle; placed anywhere, turned by any angle"));
        chest.snap = 16;
        assert!(anchor_said(&chest).ends_with("placed on a grid of 16 px, turned in quarters"));
        assert!(anchor_said(&lamp()).ends_with("placed on the tiles, turned in quarters"));
        for m in Mark::ALL {
            assert_eq!(Mark::named(m.word()), Some(m));
        }
    }
}
