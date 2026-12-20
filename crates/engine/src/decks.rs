//! Raised walk surfaces: props whose top is walked on ([`PropDef::walk_on`]: a pier's deck, a
//! bridge, a ramp, a stage). The game's rules stay on the flat map (collision, paths, fights,
//! saves); only the drawing goes up: whoever stands on such a prop's footprint, and what lies or
//! stands there, is drawn on its top ([`Decks::height_at`]), and the pointer and the marks on the
//! ground follow ([`lift`]).
//!
//! A map's decks are found when it is entered (its scenery, and placed props that are walked on);
//! a map without them has an empty list and asks nothing more.

use gfx::prelude::*;

use crate::defs::{Database, PropDef, WalkOn, WalkShape};
use crate::entity::Facing;

/// One walked-on prop where it stands: its footprint (world pixels), the way its length runs
/// (a unit step along the ground toward its front) and its top.
#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub rect: Rect,
    /// Toward its front (a ramp's high end): one of the four ground directions.
    pub front: Vec2,
    pub top: WalkOn,
}

/// How near an edge still counts as on it (world pixels): two decks side by side leave no gap.
const EDGE: f32 = 0.01;

impl Deck {
    /// Prop `p` standing with its feet (the hitbox's bottom middle) at `feet`, facing `facing`,
    /// mirrored when `flip` (scenery placed mirrored: width and depth swapped about its middle, as
    /// its model is drawn). None when it isn't walked on.
    pub fn of(p: &PropDef, feet: Vec2, facing: Facing, flip: bool) -> Option<Deck> {
        let top = p.walk_on.clone()?;
        let [w, h] = p.hitbox_facing(facing);
        let middle = feet - vec2(0.0, h / 2.0);
        let (w, h) = if flip { (h, w) } else { (w, h) };
        // (A model facing down shows its front to the south: turned with the prop, as its model is.)
        let (dx, dy) = if p.turns() { facing.dir() } else { Facing::Down.dir() };
        let front = if flip { vec2(dy, dx) } else { vec2(dx, dy) };
        Some(Deck { rect: Rect::new(middle.x - w / 2.0, middle.y - h / 2.0, w, h), front, top })
    }

    /// The height of its top over ground point `p` (world pixels), None off its footprint.
    pub fn height_at(&self, p: Vec2) -> Option<f32> {
        let r = self.rect;
        if p.x < r.x - EDGE || p.x > r.right() + EDGE || p.y < r.y - EDGE || p.y > r.bottom() + EDGE {
            return None;
        }
        // How far along its length (0 at its back, 1 at its front).
        let along = if self.front.x != 0.0 { (p.x - r.x) / r.w.max(1e-3) } else { (p.y - r.y) / r.h.max(1e-3) };
        let along = if self.front.x + self.front.y < 0.0 { 1.0 - along } else { along }.clamp(0.0, 1.0);
        Some(profile(&self.top, along))
    }
}

/// The tiles with chasm cells that `deck` carries walkers over (`runtime/chasms.rs`: no chasm in
/// play there, walked without collision paint): those whose middle lies on it, where nothing else
/// keeps walkers off (the collision layer's *Solid*, a tile layer's wall: `walls`, a tile a grid
/// entry, or ground beside the chasm's cells blocking half the tile or more).
pub fn bridged(deck: &Deck, map: &crate::map::Map, table: &crate::ground::MaterialTable, walls: &[bool]) -> Vec<(i32, i32)> {
    let ts = crate::project::TILE_SIZE as f32;
    let mut out = Vec::new();
    if map.ground.is_empty() || table.chasm.iter().all(Option::is_none) {
        return out;
    }
    let half = crate::ground::CELLS * crate::ground::CELLS;
    for t in crate::grid::tiles_of_rect(deck.rect, ts) {
        if !map.in_bounds(t.0, t.1) || !deck.rect.contains(vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts)) {
            continue;
        }
        let (tx, ty) = (t.0 as u32, t.1 as u32);
        if map.collision_at(tx, ty) == crate::map::CollisionOverride::Solid || walls.get((ty * map.width + tx) as usize).copied().unwrap_or(false) {
            continue;
        }
        let chasm = map.ground.count_in_tile(tx, ty, |v| table.chasm_of(v).is_some());
        let other = map.ground.count_in_tile(tx, ty, |v| table.chasm_of(v).is_none() && table.walk_of(v).blocks_walking());
        if chasm > 0 && other * 2 < half {
            out.push(t);
        }
    }
    out
}

/// The height of top `w` at `t` along its length (0 at its back, 1 at its front).
pub fn profile(w: &WalkOn, t: f32) -> f32 {
    let h = w.height.max(0.0);
    // (A parabola: level at its top, steepest at its ends.)
    let bulge = 1.0 - (2.0 * t - 1.0).powi(2);
    match w.shape {
        WalkShape::Flat => h,
        WalkShape::Ramp => h * t,
        WalkShape::Arch => h * bulge,
        WalkShape::Sag => (h - w.dip.max(0.0) * bulge).max(0.0),
    }
}

/// The decks of a map ([`Decks::of_map`]) and of its placed props.
#[derive(Clone, Debug, Default)]
pub struct Decks {
    list: Vec<Deck>,
    /// What all of them cover (a quick no for every point elsewhere).
    bounds: Option<Rect>,
}

impl Decks {
    /// The map's scenery that is walked on.
    pub fn of_map(map: &crate::map::Map, db: &Database) -> Decks {
        let props: Vec<Option<&PropDef>> = map.decor_defs.iter().map(|id| db.prop(id).filter(|p| p.walk_on.is_some())).collect();
        let mut d = Decks::default();
        if props.iter().all(Option::is_none) {
            return d;
        }
        for c in &map.decor {
            if let Some(p) = props.get(c.def as usize).copied().flatten() {
                d.push(Deck::of(p, vec2(c.x as f32, c.y as f32), c.facing(), c.flip));
            }
        }
        d
    }

    /// The map's scenery and placed props that are walked on (as the map is saved: what the editor
    /// shows; the game follows placed props as they are in play).
    pub fn of_placed(map: &crate::map::Map, db: &Database) -> Decks {
        let mut d = Decks::of_map(map, db);
        for e in map.entities.iter().filter(|e| e.kind == crate::entity::EntityKind::Prop) {
            if let Some(p) = db.prop(&e.def).filter(|p| p.walk_on.is_some()) {
                d.push(Deck::of(p, vec2(e.x, e.y), e.facing, false));
            }
        }
        d
    }

    /// Adds a deck (nothing for None).
    pub fn push(&mut self, deck: Option<Deck>) {
        let Some(deck) = deck else { return };
        let r = deck.rect;
        self.bounds = Some(match self.bounds {
            Some(b) => {
                let (lo, hi) = (vec2(b.x.min(r.x), b.y.min(r.y)), vec2(b.right().max(r.right()), b.bottom().max(r.bottom())));
                Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
            }
            None => r,
        });
        self.list.push(deck);
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Every deck.
    pub fn iter(&self) -> impl Iterator<Item = &Deck> {
        self.list.iter()
    }

    /// Whether ground point `p` lies on a deck's footprint (a ramp's or an arch's low end too, where
    /// its top is at the ground).
    pub fn covers(&self, p: Vec2) -> bool {
        self.at(p).is_some()
    }

    /// The deck under ground point `p` with its height there: the highest where several overlap.
    pub fn at(&self, p: Vec2) -> Option<(&Deck, f32)> {
        let b = self.bounds?;
        if p.x < b.x - 1.0 || p.x > b.right() + 1.0 || p.y < b.y - 1.0 || p.y > b.bottom() + 1.0 {
            return None;
        }
        self.list.iter().filter_map(|d| Some((d, d.height_at(p)?))).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How high the walked-on top is over ground point `p` (world pixels): 0 off every deck.
    pub fn height_at(&self, p: Vec2) -> f32 {
        self.at(p).map_or(0.0, |(_, h)| h)
    }

    /// The ground point the pointer at a screen point shows, when what is seen there may be a
    /// deck: `ground` is the point on the ground under it (the view's `to_world`). A top `h` high
    /// shows [`lift`]`(h)` further on the ground; the point whose top is seen there is found in a
    /// few steps (a ramp's or an arch's height changes along it).
    pub fn seen_at(&self, ground: Vec2) -> Vec2 {
        if self.is_empty() {
            return ground;
        }
        // (The nearest top first: a pointer over a pier's front edge is on the pier, not on the
        // water behind it.)
        let mut p = ground;
        let mut best: Option<Vec2> = None;
        for _ in 0..8 {
            let h = self.height_at(p);
            let next = ground - lift(h);
            if (next - p).length_squared() < 0.01 {
                best = Some(next);
                break;
            }
            p = next;
        }
        let p = best.unwrap_or(p);
        // (The point found must show where the pointer is: else the ground, seen past the deck's edge.)
        if (p + lift(self.height_at(p)) - ground).length() < 1.0 {
            p
        } else {
            ground
        }
    }
}

/// The middle of prop `p`'s footprint standing with its feet at `feet`, facing `facing` (mirrored
/// or not, the middle stays): where a thing standing on a deck asks the deck's height, so that a
/// railing along a deck's edge stands on it.
pub fn prop_middle(p: &PropDef, feet: Vec2, facing: Facing, _flip: bool) -> Vec2 {
    feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0)
}

/// Light `l` of something standing on a deck `h` world pixels high: its circle where the deck's
/// top shows it, its lamp that much higher.
pub fn raised_light(l: crate::render::lighting::Light, h: f32) -> crate::render::lighting::Light {
    if h == 0.0 {
        return l;
    }
    crate::render::lighting::Light { pos: l.pos + lift(h), height: l.height + h, ..l }
}

/// How far a point `h` world pixels above the ground shows from that ground point, as a step on
/// the ground (world pixels): the ground point the screen shows at the same place is this far
/// toward the north-west. (Upright things rise [`crate::render::iso::HEIGHT`] of their height on the
/// screen, at the upright scale: √2 times the ground's.)
pub fn lift(h: f32) -> Vec2 {
    let d = h * crate::render::iso::HEIGHT * crate::render::iso::UPRIGHT;
    vec2(-d, -d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walked(height: f32, shape: WalkShape, dip: f32) -> PropDef {
        PropDef { id: "deck".into(), model: "deck".into(), hitbox: [32.0, 96.0], walk_on: Some(WalkOn { height, shape, dip, step: String::new() }), ..Default::default() }
    }

    #[test]
    fn a_flat_deck_is_its_height_over_its_footprint_and_nothing_beside_it() {
        let p = walked(12.0, WalkShape::Flat, 0.0);
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Down, false).unwrap();
        assert_eq!(d.rect, Rect::new(84.0, 104.0, 32.0, 96.0));
        assert_eq!(d.height_at(vec2(100.0, 150.0)), Some(12.0));
        // (Its edges count: decks side by side leave no gap.)
        assert_eq!(d.height_at(vec2(84.0, 104.0)), Some(12.0));
        assert_eq!(d.height_at(vec2(83.0, 150.0)), None);
        assert_eq!(d.height_at(vec2(100.0, 201.0)), None);
        assert!(Deck::of(&PropDef::default(), vec2(0.0, 0.0), Facing::Down, false).is_none());
    }

    #[test]
    fn a_ramp_rises_toward_its_front_as_it_is_turned() {
        let p = walked(12.0, WalkShape::Ramp, 0.0);
        // Facing down: its front to the south (larger y).
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Down, false).unwrap();
        assert_eq!(d.height_at(vec2(100.0, 104.0)), Some(0.0));
        assert_eq!(d.height_at(vec2(100.0, 152.0)), Some(6.0));
        assert_eq!(d.height_at(vec2(100.0, 200.0)), Some(12.0));
        // Facing up: its front to the north.
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Up, false).unwrap();
        assert_eq!(d.height_at(vec2(100.0, 104.0)), Some(12.0));
        assert_eq!(d.height_at(vec2(100.0, 200.0)), Some(0.0));
        // Facing right: turned a quarter (96 wide, 32 deep), its front to the east.
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Right, false).unwrap();
        assert_eq!(d.rect, Rect::new(52.0, 168.0, 96.0, 32.0));
        assert_eq!(d.height_at(vec2(52.0, 184.0)), Some(0.0));
        assert_eq!(d.height_at(vec2(148.0, 184.0)), Some(12.0));
        // Facing left: its front to the west.
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Left, false).unwrap();
        assert_eq!(d.height_at(vec2(52.0, 184.0)), Some(12.0));
        assert_eq!(d.height_at(vec2(124.0, 184.0)), Some(3.0));
    }

    #[test]
    fn scenery_placed_mirrored_swaps_its_footprint_and_its_length() {
        let p = walked(12.0, WalkShape::Ramp, 0.0);
        // (Mirrored as its model: x and z swapped about its middle, 100,152.)
        let d = Deck::of(&p, vec2(100.0, 200.0), Facing::Down, true).unwrap();
        assert_eq!(d.rect, Rect::new(52.0, 136.0, 96.0, 32.0));
        assert_eq!(d.front, vec2(1.0, 0.0));
        assert_eq!(d.height_at(vec2(148.0, 150.0)), Some(12.0));
    }

    #[test]
    fn an_arch_and_a_sag_follow_their_curves() {
        let a = walked(10.0, WalkShape::Arch, 0.0);
        let d = Deck::of(&a, vec2(100.0, 200.0), Facing::Down, false).unwrap();
        assert_eq!(d.height_at(vec2(100.0, 104.0)), Some(0.0));
        assert_eq!(d.height_at(vec2(100.0, 152.0)), Some(10.0));
        assert_eq!(d.height_at(vec2(100.0, 200.0)), Some(0.0));
        assert!((d.height_at(vec2(100.0, 128.0)).unwrap() - 7.5).abs() < 1e-4);
        let s = walked(20.0, WalkShape::Sag, 8.0);
        let d = Deck::of(&s, vec2(100.0, 200.0), Facing::Left, false).unwrap();
        assert_eq!(d.height_at(vec2(52.0, 184.0)), Some(20.0));
        assert_eq!(d.height_at(vec2(100.0, 184.0)), Some(12.0));
        assert_eq!(d.height_at(vec2(148.0, 184.0)), Some(20.0));
        // (A sag never goes under the ground.)
        assert_eq!(profile(&WalkOn { height: 4.0, shape: WalkShape::Sag, dip: 9.0, step: String::new() }, 0.5), 0.0);
    }

    #[test]
    fn where_decks_overlap_the_highest_top_counts() {
        let mut decks = Decks::default();
        assert_eq!(decks.height_at(vec2(100.0, 150.0)), 0.0);
        decks.push(Deck::of(&walked(12.0, WalkShape::Flat, 0.0), vec2(100.0, 200.0), Facing::Down, false));
        decks.push(Deck::of(&walked(20.0, WalkShape::Ramp, 0.0), vec2(100.0, 200.0), Facing::Down, false));
        // (The ramp is lower than the deck at its back half, higher at its front.)
        assert_eq!(decks.height_at(vec2(100.0, 110.0)), 12.0);
        assert_eq!(decks.height_at(vec2(100.0, 200.0)), 20.0);
        assert_eq!(decks.height_at(vec2(300.0, 200.0)), 0.0);
        assert_eq!(decks.len(), 2);
    }

    #[test]
    fn the_pointer_over_a_deck_finds_the_point_whose_top_it_sees() {
        let mut decks = Decks::default();
        decks.push(Deck::of(&walked(12.0, WalkShape::Flat, 0.0), vec2(100.0, 200.0), Facing::Down, false));
        // A point on the deck: its top shows `lift(12)` from it on the ground.
        let on = vec2(100.0, 150.0);
        let shown = on + lift(12.0);
        assert_eq!(decks.seen_at(shown), on);
        // Far from it: the ground itself.
        assert_eq!(decks.seen_at(vec2(400.0, 400.0)), vec2(400.0, 400.0));
        // A ramp: the point found shows exactly under the pointer.
        let mut ramp = Decks::default();
        ramp.push(Deck::of(&walked(12.0, WalkShape::Ramp, 0.0), vec2(100.0, 200.0), Facing::Down, false));
        let on = vec2(100.0, 170.0);
        let shown = on + lift(ramp.height_at(on));
        let found = ramp.seen_at(shown);
        assert!((found + lift(ramp.height_at(found)) - shown).length() < 0.5, "{found} for {on}");
        // The lift is toward the north-west, about 1.22 world pixels a pixel of height each way.
        assert!((lift(10.0).x + 12.247).abs() < 0.01 && lift(10.0).x == lift(10.0).y);
    }
}
