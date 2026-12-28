//! The ground before a building's walls ([`WallFoot`]): where a scatter set that stands against walls puts its things
//! ([`crate::decor::ScatterDef::against_walls`]).

use super::*;

/// The foot of one wall the view shows, on the map (world pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct WallFoot {
    /// The wall faces south (its foot runs from west to east), else east (from north to south).
    pub south: bool,
    /// Its left or upper end, and how long it is.
    pub at: Vec2,
    pub len: f32,
    /// Its doors: from where to where along it nothing is put.
    pub doors: Vec<(f32, f32)>,
}

/// This much beside a door stays free too (world pixels).
const BESIDE_DOOR: f32 = 14.0;

impl WallFoot {
    /// Footprint `size` (along the wall, out from it) with its middle `along` it, `gap` off it.
    pub fn rect(&self, along: f32, size: Vec2, gap: f32) -> gfx::math::Rect {
        if self.south {
            gfx::math::Rect::new(self.at.x + along - size.x / 2.0, self.at.y + gap, size.x, size.y)
        } else {
            gfx::math::Rect::new(self.at.x + gap, self.at.y + along - size.x / 2.0, size.y, size.x)
        }
    }

    /// Whether something `wide` with its middle `along` the wall stands before it whole and leaves its doors free.
    pub fn fits(&self, along: f32, wide: f32) -> bool {
        let (a, b) = (along - wide / 2.0, along + wide / 2.0);
        a >= 2.0 && b <= self.len - 2.0 && self.doors.iter().all(|&(from, to)| b <= from || a >= to)
    }
}

impl Placed<'_> {
    /// The feet of the walls the view shows (mirrored when `flip`). None for rooms, roofs alone and round buildings.
    pub fn wall_feet(&self, flip: bool) -> Vec<WallFoot> {
        if self.shape.round || !self.shape.walls {
            return Vec::new();
        }
        let r = self.footprint(flip);
        let mut out = vec![WallFoot { south: true, at: vec2(r.x, r.y + r.h), len: r.w, doors: vec![] }, WallFoot { south: false, at: vec2(r.x + r.w, r.y), len: r.h, doors: vec![] }];
        for o in self.shape.openings.iter().filter(|o| o.sill <= 0.0) {
            let (mut p, mut n) = self.opening_at(o);
            if flip {
                let m = self.middle();
                (p, n) = (m + vec2(p.y - m.y, p.x - m.x), vec2(n.y, n.x));
            }
            let half = o.size[0] / 2.0 + BESIDE_DOOR;
            for w in &mut out {
                let (way, along) = if w.south { (vec2(0.0, 1.0), p.x - w.at.x) } else { (vec2(1.0, 0.0), p.y - w.at.y) };
                if n.dot(way) > 0.5 {
                    w.doors.push((along - half, along + half));
                }
            }
        }
        out
    }
}
