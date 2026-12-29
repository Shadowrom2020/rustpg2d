//! Zones (portals, spawn points, trigger areas) and map-edge links.

use gfx::math::{vec2, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::events::Trigger;

// (A trap's spec is the big one; a map has few zones.)
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ZoneKind {
    /// Named arrival point (`Zone::name` is the spawn name).
    Spawn,
    /// Entering the zone moves the player to `target_spawn` on `target_map`.
    Portal {
        target_map: String,
        target_spawn: String,
        /// Left by its door: walking onto the zone doesn't leave; using the door that stands in it
        /// (E in front of it, or a click on it) does. Inside a building the way out is a door in
        /// its wall, which stands whole in the low near wall. Characters on their schedules
        /// still go out and come in through the zone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_door: bool,
    },
    /// Generic area firing `Enter` / `Leave` / `Interact` triggers.
    Trigger,
    /// Invisible area where up to `count` characters spawn (typically enemies).
    Spawner { character: String, count: u32, respawn: Respawn },
    /// One end of a two-way map transition: entering it moves the player next to the zone
    /// `target_zone` on `target_map` (its counterpart, which leads back here).
    Transition { target_map: String, target_zone: String },
    /// The water of a fishing spot: facing it from the shore, Interact casts a line onto it
    /// (the fishing minigame); fish shadows mark it. The zone's loot table is the catch
    /// (chances are weights: one catch per fish landed). `rod`: item needed ("" = none).
    FishingSpot { rod: String },
    /// A looping sound heard here: at `volume` (0..1) inside the zone, fading to nothing
    /// `fade` tiles away from it (birds over a meadow, a river, a tavern's murmur).
    Ambience { sound: String, volume: f32, fade: f32 },
    /// Invisible area where a group of monsters spawns: the listed ones (`Fixed`), or with a
    /// difficulty (Low, Moderate, High) a group picked from them within the party's XP budget
    /// by the SRD 5.2.1's table (`srd::encounter`). Respawns like a spawner.
    Encounter {
        monsters: Vec<crate::srd::encounter::EncounterEntry>,
        #[serde(default)]
        difficulty: crate::srd::encounter::Difficulty,
        respawn: Respawn,
        /// The level the party is meant to have here (0 = not said: the map's own *Meant for level*, else 1). The game never reads it: the editor
        /// says how hard the encounter is for the game's party at this level, and scales it to the party on request.
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        level: u32,
    },
    /// A pit or a ledge's edge `height_ft` deep: the hero walking in falls (1d6 bludgeoning per
    /// 10 ft, prone) and lands on the nearest *Spawn* zone named `target_spawn` on `target_map`
    /// ("" = this map), or with no spawn on the first open tile past the zone; a running hero
    /// jumps it when it is narrow enough. Characters keep off it; fliers cross it.
    Drop {
        height_ft: u32,
        #[serde(default)]
        target_map: String,
        #[serde(default)]
        target_spawn: String,
    },
    /// A trap: noticed by the hero's passive Perception or Investigation (or a Search),
    /// disarmed with Thieves' Tools, sprung by walking in (`srd::traps`).
    Trap { trap: crate::srd::traps::TrapSpec },
    /// A way out to the world map `world` (*World* in the Project browser): walking in opens its
    /// travel screen with the party at the place `place` (a place's id on that world map), which
    /// becomes known. Leaving the screen without travelling puts the hero beside the zone.
    WorldExit { world: String, place: String },
}

/// When defeated spawner characters come back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Respawn {
    /// Defeated ones stay dead for good (saved).
    Never,
    /// The full group is back every time the map is entered.
    OnEnter,
    /// Each defeated one returns `minutes` later by the game's clock (and the group is full on
    /// map enter). Time slept, rested or travelled counts; a paused game doesn't. Nobody comes
    /// back while a fight runs on the map: who is due appears when it is over.
    After {
        /// Minutes of the game's clock (not real time) until a defeated one is back: 60 = an hour.
        #[serde(default = "an_hour")]
        minutes: f32,
    },
}

/// `Respawn::After`'s minutes when a file leaves them out (and a new zone's).
fn an_hour() -> f32 {
    60.0
}

impl Respawn {
    pub fn label(&self) -> &'static str {
        match self {
            Respawn::Never => "Never",
            Respawn::OnEnter => "On map enter",
            Respawn::After { .. } => "After time",
        }
    }
}

impl ZoneKind {
    pub fn label(&self) -> &'static str {
        match self {
            ZoneKind::Spawn => "Spawn",
            ZoneKind::Portal { .. } => "Portal",
            ZoneKind::Trigger => "Trigger",
            ZoneKind::Spawner { .. } => "Spawner",
            ZoneKind::Transition { .. } => "Map transition",
            ZoneKind::FishingSpot { .. } => "Fishing spot",
            ZoneKind::Ambience { .. } => "Ambience",
            ZoneKind::Encounter { .. } => "Encounter",
            ZoneKind::Drop { .. } => "Drop",
            ZoneKind::Trap { .. } => "Trap",
            ZoneKind::WorldExit { .. } => "World exit",
        }
    }
}

/// The tile next to an area (x, y, w, h) where arriving players stand: on the side away from
/// the map edge the area touches, or else facing the map's center.
pub fn beside_tile(map_w: u32, map_h: u32, (x, y, w, h): (u32, u32, u32, u32)) -> (u32, u32) {
    let (mx, my) = (x + w / 2, y + h / 2);
    let side = if x == 0 {
        (1, 0)
    } else if x + w >= map_w {
        (-1, 0)
    } else if y == 0 {
        (0, 1)
    } else if y + h >= map_h {
        (0, -1)
    } else {
        let (dx, dy) = (map_w as i32 / 2 - mx as i32, map_h as i32 / 2 - my as i32);
        if dx.abs() > dy.abs() { (dx.signum(), 0) } else { (0, if dy == 0 { 1 } else { dy.signum() }) }
    };
    let (tx, ty) = match side {
        (1, _) => (x as i32 + w as i32, my as i32),
        (-1, _) => (x as i32 - 1, my as i32),
        (_, 1) => (mx as i32, y as i32 + h as i32),
        _ => (mx as i32, y as i32 - 1),
    };
    (tx.clamp(0, map_w as i32 - 1) as u32, ty.clamp(0, map_h as i32 - 1) as u32)
}

/// The shape of a zone inside its rectangle of tiles. New shapes go at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ZoneShape {
    /// The whole rectangle.
    #[default]
    Rectangle,
    /// The circle or ellipse that fits in the rectangle (a round clearing's encounter, a pond's
    /// fishing spot): its corners are outside. A tile counts as in it when its middle is.
    Round,
}

impl ZoneShape {
    pub fn is_rectangle(&self) -> bool {
        *self == ZoneShape::Rectangle
    }

    /// Whether tile (`tx`, `ty`) is in this shape over the rectangle of tiles `r` (x, y, w, h): a
    /// round one has the tiles whose middle is in its ellipse.
    pub fn has_tile(self, r: (i32, i32, i32, i32), tx: i32, ty: i32) -> bool {
        if tx < r.0 || ty < r.1 || tx >= r.0 + r.2 || ty >= r.1 + r.3 {
            return false;
        }
        match self {
            ZoneShape::Rectangle => true,
            ZoneShape::Round => {
                let (dx, dy) = ((tx as f32 + 0.5 - r.0 as f32 - r.2 as f32 * 0.5) / (r.2 as f32 * 0.5).max(1e-3), (ty as f32 + 0.5 - r.1 as f32 - r.3 as f32 * 0.5) / (r.3 as f32 * 0.5).max(1e-3));
                dx * dx + dy * dy <= 1.0
            }
        }
    }

    /// Tiles from tile `t` to the nearest tile of this shape over the rectangle `r` (x, y, w, h),
    /// a diagonal step counting one: 0 = on one of them.
    pub fn tiles_from(self, r: (i32, i32, i32, i32), t: (i32, i32)) -> i32 {
        let to_rect = || {
            let dx = if t.0 < r.0 { r.0 - t.0 } else if t.0 >= r.0 + r.2 { t.0 - (r.0 + r.2 - 1) } else { 0 };
            let dy = if t.1 < r.1 { r.1 - t.1 } else if t.1 >= r.1 + r.3 { t.1 - (r.1 + r.3 - 1) } else { 0 };
            dx.max(dy)
        };
        match self {
            ZoneShape::Rectangle => to_rect(),
            ZoneShape::Round => {
                let tiles = (r.1..r.1 + r.3).flat_map(|y| (r.0..r.0 + r.2).map(move |x| (x, y))).filter(|&(x, y)| self.has_tile(r, x, y));
                // (A rectangle too small for its ellipse to hold a tile's middle: the rectangle.)
                tiles.map(|(x, y)| (x - t.0).abs().max((y - t.1).abs())).min().unwrap_or_else(to_rect)
            }
        }
    }
}

/// An area in tile coordinates: a rectangle, or the ellipse that fits in it ([`ZoneShape`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Zone {
    pub uid: u32,
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub kind: ZoneKind,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// Spawners: loot table of the spawned characters (None = the character's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loot: Option<Vec<crate::defs::LootEntry>>,
    /// The whole rectangle, or the round area (a circle or an ellipse) that fits in it.
    #[serde(default, skip_serializing_if = "ZoneShape::is_rectangle")]
    pub shape: ZoneShape,
}

impl Zone {
    /// Whether the point `p` (world pixels) is in the zone: in its rectangle, or for a round one
    /// in the ellipse that fits in it.
    pub fn contains(&self, p: Vec2, tile_size: f32) -> bool {
        let r = self.pixel_rect(tile_size);
        match self.shape {
            ZoneShape::Rectangle => r.contains(p),
            ZoneShape::Round => {
                let c = r.center();
                let (dx, dy) = ((p.x - c.x) / (r.w * 0.5).max(1e-3), (p.y - c.y) / (r.h * 0.5).max(1e-3));
                dx * dx + dy * dy <= 1.0
            }
        }
    }

    /// Whether tile (`tx`, `ty`) is in the zone (a round one: the tile's middle is in its ellipse).
    pub fn has_tile(&self, tx: i32, ty: i32) -> bool {
        self.shape.has_tile(self.tiles(), tx, ty)
    }

    /// Its rectangle of tiles: x, y, w, h.
    pub fn tiles(&self) -> (i32, i32, i32, i32) {
        (self.x as i32, self.y as i32, self.w as i32, self.h as i32)
    }

    pub fn pixel_rect(&self, tile_size: f32) -> Rect {
        Rect::new(
            self.x as f32 * tile_size,
            self.y as f32 * tile_size,
            self.w as f32 * tile_size,
            self.h as f32 * tile_size,
        )
    }

    /// Where players arriving through a map transition are placed: the tile next to the zone
    /// on the side away from the map edge it touches (else facing the map's center), so they
    /// don't walk straight back through it. Bottom-center of that tile, in pixels.
    pub fn beside_point(&self, map_w: u32, map_h: u32, tile_size: f32) -> Vec2 {
        let (tx, ty) = beside_tile(map_w, map_h, (self.x, self.y, self.w, self.h));
        vec2((tx as f32 + 0.5) * tile_size, (ty as f32 + 1.0) * tile_size - 1.0)
    }

    /// Where actors arriving at this zone are placed (bottom-center of the zone's center tile).
    pub fn arrival_point(&self, tile_size: f32) -> Vec2 {
        let cx = self.x + self.w / 2;
        let cy = self.y + self.h / 2;
        vec2((cx as f32 + 0.5) * tile_size, (cy as f32 + 1.0) * tile_size - 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Edge {
    North,
    South,
    East,
    West,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::North, Edge::South, Edge::East, Edge::West];
    pub fn label(self) -> &'static str {
        match self {
            Edge::North => "North",
            Edge::South => "South",
            Edge::East => "East",
            Edge::West => "West",
        }
    }
    pub fn opposite(self) -> Edge {
        match self {
            Edge::North => Edge::South,
            Edge::South => Edge::North,
            Edge::East => Edge::West,
            Edge::West => Edge::East,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EdgeLink {
    pub target_map: String,
    /// Added (in tiles) to the coordinate along the edge when crossing.
    #[serde(default)]
    pub offset: i32,
    /// Thickness (in tiles) of the transition strip along the edge.
    #[serde(default = "one")]
    pub depth: u32,
}

fn one() -> u32 {
    1
}

impl EdgeLink {
    pub fn new(target_map: &str) -> Self {
        EdgeLink { target_map: target_map.to_string(), offset: 0, depth: 1 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EdgeLinks {
    pub north: Option<EdgeLink>,
    pub south: Option<EdgeLink>,
    pub east: Option<EdgeLink>,
    pub west: Option<EdgeLink>,
}

impl EdgeLinks {
    pub fn get(&self, e: Edge) -> Option<&EdgeLink> {
        match e {
            Edge::North => self.north.as_ref(),
            Edge::South => self.south.as_ref(),
            Edge::East => self.east.as_ref(),
            Edge::West => self.west.as_ref(),
        }
    }
    pub fn get_mut(&mut self, e: Edge) -> &mut Option<EdgeLink> {
        match e {
            Edge::North => &mut self.north,
            Edge::South => &mut self.south,
            Edge::East => &mut self.east,
            Edge::West => &mut self.west,
        }
    }

    /// Pixel rect of the transition strip for an edge, if linked.
    pub fn strip_rect(&self, e: Edge, map_w: u32, map_h: u32, ts: f32) -> Option<Rect> {
        let d = self.get(e)?.depth.max(1) as f32 * ts;
        let (w, h) = (map_w as f32 * ts, map_h as f32 * ts);
        Some(match e {
            Edge::North => Rect::new(0.0, 0.0, w, d),
            Edge::South => Rect::new(0.0, h - d, w, d),
            Edge::West => Rect::new(0.0, 0.0, d, h),
            Edge::East => Rect::new(w - d, 0.0, d, h),
        })
    }

    /// The linked edge the actor at `pos` is crossing while moving with `dir`, if any.
    pub fn crossing(&self, pos: Vec2, dir: Vec2, map_w: u32, map_h: u32, ts: f32) -> Option<Edge> {
        Edge::ALL.into_iter().find(|&e| {
            let moving_out = match e {
                Edge::North => dir.y < 0.0,
                Edge::South => dir.y > 0.0,
                Edge::West => dir.x < 0.0,
                Edge::East => dir.x > 0.0,
            };
            moving_out
                && self
                    .strip_rect(e, map_w, map_h, ts)
                    .is_some_and(|r| r.contains(pos))
        })
    }
}

/// Where an actor leaving through `edge` at `pos` arrives on the destination map.
/// The coordinate along the edge is kept (plus `link.offset` tiles); the actor is
/// placed just inside the opposite edge, past the destination's transition strip.
pub fn edge_destination(
    edge: Edge,
    pos: Vec2,
    link: &EdgeLink,
    dst_w: u32,
    dst_h: u32,
    dst_links: &EdgeLinks,
    ts: f32,
) -> Vec2 {
    let back_depth = dst_links.get(edge.opposite()).map_or(0, |l| l.depth) as f32;
    let inset = (back_depth + 0.5) * ts;
    let (w, h) = (dst_w as f32 * ts, dst_h as f32 * ts);
    let off = link.offset as f32 * ts;
    let clamp_x = |x: f32| x.clamp(ts * 0.5, w - ts * 0.5);
    let clamp_y = |y: f32| y.clamp(ts, h - 1.0);
    match edge {
        Edge::North => vec2(clamp_x(pos.x + off), clamp_y(h - inset)),
        Edge::South => vec2(clamp_x(pos.x + off), clamp_y(inset + ts * 0.5)),
        Edge::West => vec2(w - inset, clamp_y(pos.y + off)),
        Edge::East => vec2(inset, clamp_y(pos.y + off)),
    }
}

#[cfg(test)]
mod beside_tests {
    use super::*;

    #[test]
    fn arrival_is_next_to_the_zone_inside_the_map() {
        assert_eq!(beside_tile(40, 30, (39, 14, 1, 3)), (38, 15));
        assert_eq!(beside_tile(40, 30, (18, 0, 3, 1)), (19, 1));
        assert_eq!(beside_tile(40, 30, (5, 14, 2, 2)), (7, 15));
    }

    /// A round zone is the ellipse in its rectangle: its corners are out, its middle and the
    /// middles of its sides in; a rectangle is all of it. Old zones (no shape written) read as
    /// rectangles, and a rectangle isn't written.
    #[test]
    fn a_round_zone_leaves_out_its_corners() {
        let mut z = Zone { uid: 1, name: "clearing".into(), x: 10, y: 10, w: 6, h: 4, kind: ZoneKind::Trigger, triggers: vec![], loot: None, shape: ZoneShape::Rectangle };
        let ts = 32.0;
        let corner = vec2(10.0 * ts + 2.0, 10.0 * ts + 2.0);
        assert!(z.contains(corner, ts) && z.has_tile(10, 10));
        z.shape = ZoneShape::Round;
        assert!(!z.contains(corner, ts) && !z.has_tile(10, 10) && !z.has_tile(15, 13));
        assert!(z.contains(vec2(13.0 * ts, 12.0 * ts), ts) && z.has_tile(12, 11) && z.has_tile(10, 11) && z.has_tile(15, 12));
        assert!(!z.has_tile(16, 12) && !z.has_tile(9, 11), "outside the rectangle");
        let old: Zone = ron::from_str("(uid: 1, name: \"a\", x: 0, y: 0, w: 1, h: 1, kind: Trigger)").unwrap();
        assert_eq!(old.shape, ZoneShape::Rectangle);
        assert!(!ron::to_string(&old).unwrap().contains("shape"));
        assert!(ron::to_string(&z).unwrap().contains("shape:Round"));
    }

    /// The tiles from a tile to a zone follow its shape: beside a round zone's cut-off corner the
    /// nearest of its tiles is farther than the rectangle's corner.
    #[test]
    fn tiles_to_a_round_zone_are_counted_to_its_round_edge() {
        let r = (10, 10, 9, 9);
        assert_eq!(ZoneShape::Rectangle.tiles_from(r, (8, 8)), 2);
        assert_eq!(ZoneShape::Rectangle.tiles_from(r, (10, 10)), 0);
        // (The 9 x 9 circle's corner: its nearest tile is (11, 11).)
        assert!(!ZoneShape::Round.has_tile(r, 10, 10) && !ZoneShape::Round.has_tile(r, 11, 10) && ZoneShape::Round.has_tile(r, 11, 11) && ZoneShape::Round.has_tile(r, 12, 10));
        assert_eq!(ZoneShape::Round.tiles_from(r, (10, 10)), 1);
        assert_eq!(ZoneShape::Round.tiles_from(r, (8, 8)), 3);
        // The middles of its sides and inside: as the rectangle.
        assert_eq!(ZoneShape::Round.tiles_from(r, (14, 8)), 2);
        assert_eq!(ZoneShape::Round.tiles_from(r, (14, 14)), 0);
        assert_eq!(ZoneShape::Round.tiles_from(r, (20, 14)), 2);
        // A zone of one tile is that tile, round or not.
        assert_eq!(ZoneShape::Round.tiles_from((3, 3, 1, 1), (5, 4)), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_requires_outward_movement() {
        let links = EdgeLinks { east: Some(EdgeLink::new("forest")), ..Default::default() };
        let p = vec2(10.0 * 16.0 - 4.0, 50.0);
        assert_eq!(links.crossing(p, vec2(1.0, 0.0), 10, 10, 16.0), Some(Edge::East));
        assert_eq!(links.crossing(p, vec2(-1.0, 0.0), 10, 10, 16.0), None);
        assert_eq!(links.crossing(p, vec2(0.0, -1.0), 10, 10, 16.0), None);
        // Unlinked edge never triggers.
        assert_eq!(links.crossing(vec2(4.0, 50.0), vec2(-1.0, 0.0), 10, 10, 16.0), None);
    }

    #[test]
    fn destination_keeps_parallel_coordinate() {
        let ts = 16.0;
        let mut link = EdgeLink::new("forest");
        let dst = EdgeLinks {
            west: Some(EdgeLink { target_map: "village".into(), offset: 0, depth: 2 }),
            ..Default::default()
        };
        // Leaving east at y=100 lands on the west side of the destination, past its 2-tile strip.
        let d = edge_destination(Edge::East, vec2(159.0, 100.0), &link, 20, 20, &dst, ts);
        assert_eq!(d, vec2(2.5 * ts, 100.0));
        assert!(dst.crossing(d, vec2(-1.0, 0.0), 20, 20, ts).is_none());
        // Offset shifts along the edge, and results are clamped to the destination map.
        link.offset = 3;
        let d = edge_destination(Edge::North, vec2(40.0, 2.0), &link, 4, 8, &EdgeLinks::default(), ts);
        assert_eq!(d.x, 4.0 * ts - ts * 0.5);
        assert_eq!(d.y, 8.0 * ts - 0.5 * ts);
    }
}
