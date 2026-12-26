//! What hangs on a building's wall (a shop sign, a wall lamp): which wall it is on, and how far that wall stands out where
//! it hangs (an upper storey, a wall that leans or bulges), so that it is drawn on the wall there and not inside it.

use super::*;
use crate::defs::PropDef;
use crate::entity::Facing;

/// Props that hang on a wall's face (signs, torches, the windows put on walls): scenery with a 3D model that
/// turns, blocks nothing and stands on nothing of its own, on the wall pieces' grid (*Snap to*
/// 32), at least a wall piece wide and 9 to 12 px deep, the model's back on the hitbox's front
/// edge. Facing south it lies on the south face of an east-to-west wall piece; turned to face
/// east, on the east face of a north-to-south one.
pub fn hangs_on_wall(p: &PropDef) -> bool {
    !p.solid && !p.flat && !p.door && p.block <= 0.0 && p.building.is_none() && !p.model.is_empty() && p.snap >= 32 && p.hitbox[0] >= 30.0 && p.hitbox[1] > 8.0 && p.hitbox[1] <= 12.0
}

/// How far off a building's wall line something may be and still hang on it (world pixels: scenery stands on whole ones).
const ON_WALL: f32 = 2.0;

/// The building of `map`'s scenery on whose wall something hangs, and where.
pub struct HungOn<'a> {
    pub prop: &'a PropDef,
    placed: Placed<'a>,
    flip: bool,
    /// The place on the wall's line, and the way out of the wall (the map).
    pub at: Vec2,
    pub out: Vec2,
}

/// The building whose wall prop `p` hangs on facing `facing` at `feet`: on a south or an east wall, as the editor hangs it.
/// None for anything else, and on a wall piece.
pub fn hung_on<'a>(map: &crate::map::Map, db: &'a Database, p: &PropDef, facing: Facing, feet: Vec2) -> Option<HungOn<'a>> {
    if !hangs_on_wall(p) {
        return None;
    }
    let (at, out) = match facing {
        Facing::Down => (feet, vec2(0.0, 1.0)),
        Facing::Right => (feet + vec2(p.hitbox[1], -p.hitbox[0]) / 2.0, vec2(1.0, 0.0)),
        _ => return None,
    };
    let houses: Vec<Option<&PropDef>> = map.decor_defs.iter().map(|id| db.prop(id).filter(|h| h.model.is_empty() && h.building.as_ref().is_some_and(|b| b.walls && !b.round))).collect();
    if houses.iter().all(Option::is_none) {
        return None;
    }
    map.decor.iter().find_map(|d| {
        let prop = (*houses.get(d.def as usize)?)?;
        let placed = Placed { shape: prop.building.as_ref()?, hitbox: prop.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: d.facing() };
        let r = placed.footprint(d.flip);
        let (off, along, len) = if out.x > 0.0 { (r.x + r.w - at.x, at.y - r.y, r.h) } else { (r.y + r.h - at.y, at.x - r.x, r.w) };
        (off.abs() <= ON_WALL && (0.0..=len).contains(&along)).then_some(HungOn { prop, placed, flip: d.flip, at, out })
    })
}

impl HungOn<'_> {
    /// The seed of the house it hangs on ([`seed`]).
    pub fn seed(&self) -> u32 {
        seed(&self.prop.id, Some(self.placed.feet))
    }

    /// How far the wall of the building, built in `style`, stands out over its line where something `half` to each side is
    /// on it from `low` to `high` up (world pixels; below 0 where the wall leans in): an upper storey's overhang, and how
    /// the wall leans and bulges there, where it comes out furthest.
    pub fn stands_out(&self, style: Option<&BuildingStyleDef>, half: f32, (low, high): (f32, f32)) -> f32 {
        let look = Look::of(self.placed.shape, self.placed.hitbox, style, self.seed());
        if look.plain {
            return 0.0;
        }
        let field = Field::of(&look, self.placed.shape, self.placed.hitbox);
        let local = |p: Vec2| self.placed.to_local(if self.flip { self.placed.mirror_point(p) } else { p }) / U;
        let along = vec2(self.out.y, -self.out.x);
        let (from, n) = (local(self.at), (local(self.at + self.out) - local(self.at)) * U);
        let mut most = f32::MIN;
        for i in 0..=8 {
            let y = (low + (high - low) * i as f32 / 8.0).max(0.0) / U;
            for side in [-1.0, 0.0, 1.0] {
                let p = if side == 0.0 { from } else { local(self.at + along * half * side) };
                let q = field.at(vec3(p.x, y, p.y));
                most = most.max(vec2(q.x - p.x, q.z - p.y).dot(n));
            }
        }
        most * U
    }
}
