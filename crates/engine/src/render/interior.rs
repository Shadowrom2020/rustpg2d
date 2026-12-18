//! The light inside a building (a map lit *Indoors*, 0.41 *Interiors*): no sun; a dim fill
//! ([`super::lighting::INDOOR_FILL`]) where nothing else reaches, the lamps, candles and fires as
//! every dark map has them, and daylight through the windows ([`crate::defs::PropDef::window`]):
//!
//! - **the sun's patch:** the window's shape cast on the floor along the sun's rays of the hour
//!   ([`patches`]): it moves and stretches with the sun through the day (east in the morning,
//!   south at noon, west in the evening, as outdoors: `scene3d::sun`), warm and long at dusk, and
//!   only where the sun stands on the window's outside; past the floor it runs on up the wall it
//!   reaches (the light map lights a wall by the ground behind it). Its mullions cross it.
//! - **the sky's light:** a soft band just inside every window by day, whichever way it faces
//!   (a faint cool one at night: the moon).
//! - **the room's fill:** a room with windows is lit through by day ([`fills`]): more windows,
//!   more light; at dusk warmer, at night none. A room without windows stays at the fill.
//!
//! All of it lies in the light map ([`super::lighting::LightPass::draw_indoors`]); the scene's
//! shader is told the patches near the view so that the shadows of the nearest one or two lamps
//! or windows ([`casters`]) take their light away where something stands in it
//! (`scene3d::indoor`). Rain dims what comes in through the windows (not the lamps).

use gfx::prelude::*;

use crate::defs::PropDef;
use crate::entity::Facing;
use crate::rooms::Rooms;

/// A window of a room: where its opening is and how much light it lets in.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// The middle of its opening on the wall's inner face (ground point).
    pub at: Vec2,
    /// Along its wall (length 1).
    pub along: Vec2,
    /// Into the room (length 1).
    pub inward: Vec2,
    /// The opening's width, its sill's and top's height (world pixels).
    pub width: f32,
    pub sill: f32,
    pub top: f32,
    /// How much light it lets in ([`PropDef::window`]).
    pub strength: f32,
    /// The room it looks into (None: it couldn't be told; its facing said which side is inside).
    pub room: Option<u16>,
}

/// How high a window's opening is when its model can't say (sill, top; world pixels).
const OPENING: (f32, f32) = (14.0, 40.0);

/// The window of prop `p` placed at `feet` turned to `facing` (None: it lets in no light), with
/// its model's lowest and highest point (`span`, world pixels; None: [`OPENING`]), looking into
/// a room of `rooms`.
pub fn window_of(p: &PropDef, facing: Facing, feet: Vec2, span: Option<(f32, f32)>, rooms: &Rooms) -> Option<Window> {
    if p.window <= 0.0 {
        return None;
    }
    let r = crate::rooms::footprint(p, facing, feet);
    let along = if r.w >= r.h { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
    let (inward, room) = match rooms.inward(r) {
        Some((n, room)) => (n, Some(room)),
        None => {
            let (dx, dy) = facing.dir();
            let n = vec2(dx, dy);
            // (A facing along its wall says nothing: the room is taken to lie south or east.)
            (if n.dot(along).abs() > 0.5 { along.perp().abs() } else { n }, None)
        }
    };
    let (sill, top) = span.filter(|(lo, hi)| hi - lo > 4.0).unwrap_or(OPENING);
    Some(Window { at: r.center() + inward * (r.w.min(r.h) / 2.0), along, inward, width: r.w.max(r.h) * 0.8, sill, top, strength: p.window, room })
}

/// How much light a round room's window lets in ([`crate::defs::BuildingShape::room_wall`]: its
/// openings with a sill; a window prop says it in [`PropDef::window`]).
pub const ROUND_WINDOW: f32 = 1.0;

/// The windows of `map`'s round rooms (their openings with a sill, on the ring's inner face),
/// looking into `rooms`.
pub fn ring_windows(map: &crate::map::Map, db: &crate::defs::Database, rooms: &Rooms) -> Vec<Window> {
    let mut out = Vec::new();
    let mut look = |p: &PropDef, facing: Facing, feet: Vec2, flip: bool| {
        let Some(shape) = p.building.as_ref().filter(|b| b.is_room()) else { return };
        let facing = if p.turns() { facing } else { Facing::Down };
        for (at, inward, width, sill, top) in (crate::building::Placed { shape, hitbox: p.hitbox, feet, facing }).room_windows(flip) {
            // (The tiles along the curve's inner face are partly wall: a step or two further in.)
            let room = [8.0, 24.0, 40.0].into_iter().find_map(|d| rooms.at(at + inward * d));
            out.push(Window { at, along: inward.perp(), inward, width, sill, top, strength: ROUND_WINDOW, room });
        }
    };
    for d in &map.decor {
        if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
            look(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip);
        }
    }
    for e in map.entities.iter().filter(|e| e.kind == crate::entity::EntityKind::Prop) {
        if let Some(p) = db.prop(&e.def) {
            look(p, e.facing, vec2(e.x, e.y), false);
        }
    }
    out
}

/// The windows of `map` (its scenery's and its placed props', and its round rooms'), their
/// openings from their models (`models`, those loaded), looking into `rooms` (the editor's map
/// view; the game keeps where they stand when it enters a map).
pub fn map_windows(map: &crate::map::Map, db: &crate::defs::Database, models: &super::model::Models, rooms: &Rooms) -> Vec<Window> {
    let mut out = ring_windows(map, db, rooms);
    for d in &map.decor {
        let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| p.window > 0.0) else { continue };
        let facing = if p.turns() { d.facing() } else { Facing::Down };
        out.extend(window_of(p, facing, vec2(d.x as f32, d.y as f32), models.span(&p.model_at(0)), rooms));
    }
    for e in map.entities.iter().filter(|e| e.kind == crate::entity::EntityKind::Prop) {
        if let Some(p) = db.prop(&e.def).filter(|p| p.window > 0.0) {
            out.extend(window_of(p, e.facing, vec2(e.x, e.y), models.span(&p.model_at(0)), rooms));
        }
    }
    out
}

/// A patch of daylight on the floor: a parallelogram (`origin`, `u` along the window's width,
/// `v` from its sill's to its top's ray), its colour and strength (0..1 over what is there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub origin: Vec2,
    pub u: Vec2,
    pub v: Vec2,
    pub color: Vec3,
    pub strength: f32,
    /// How soft its edges are (a share of its size at each side).
    pub soft: f32,
    /// The sun's own patch (else the sky's band); the window it comes through.
    pub direct: bool,
    pub window: usize,
}

impl Patch {
    /// Its four corners: origin, along, far corner, up.
    pub fn corners(&self) -> [Vec2; 4] {
        [self.origin, self.origin + self.u, self.origin + self.u + self.v, self.origin + self.v]
    }

    /// The ground it covers.
    pub fn bounds(&self) -> Rect {
        let c = self.corners();
        let (lo, hi) = c.iter().fold((c[0], c[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }

    pub fn center(&self) -> Vec2 {
        self.origin + (self.u + self.v) / 2.0
    }
}

/// How far the sun's patch reaches into a room at most (world pixels from its window).
const REACH: f32 = 7.0 * 32.0;
/// How far up a wall the patch runs past the floor's end (world pixels of ground behind it).
const UP_THE_WALL: f32 = 40.0;
/// How strong a window of strength 1 lets the sun's patch in at noon.
const SUN_IN: f32 = 0.85;
/// ... the sky's band by day, and the moon's at night.
const SKY_IN: f32 = 0.35;
const MOON_IN: f32 = 0.06;

/// 0..1: how much the light is the low sun's (dawn and dusk: 1 when its ramp of
/// [`super::lighting::daylight`] is half way).
fn low_light(hour: f32) -> f32 {
    let d = super::lighting::daylight(hour);
    (d * (1.0 - d) * 4.0).clamp(0.0, 1.0)
}

/// The sun of `hour` that shines in (the direction toward it: x east, y up, z south) and how strong
/// it is (0..1), None when it is down: the outdoor sun (`scene3d::sun`).
pub fn sun(hour: f32) -> Option<(Vec3, f32)> {
    let h = hour.rem_euclid(24.0);
    let day = super::lighting::daylight(hour);
    if !(6.0..20.0).contains(&h) || day <= 0.01 {
        return None;
    }
    let (dir, ..) = super::scene3d::sun(super::scene3d::Sky::outdoor(hour));
    (dir.y > 0.03).then_some((dir, day))
}

/// The daylight patches of `windows` at `hour` with rain `rain` (0..1): for each window its sky's
/// band (by day; a faint moon at night) and, where the sun stands on its outside, the sun's patch,
/// stopped where its room ends (`rooms`) and a little up the wall there.
pub fn patches(windows: &[Window], rooms: &Rooms, hour: f32, rain: f32) -> Vec<Patch> {
    let rain = rain.clamp(0.0, 1.0);
    let day = super::lighting::daylight(hour);
    let low = low_light(hour);
    let mut out = Vec::new();
    let sun = sun(hour);
    for (k, w) in windows.iter().enumerate() {
        // The sky's band: straight in, as wide as the window and a bit more.
        let (sky, strength) = if day > 0.01 {
            (vec3(0.86, 0.90, 1.0).lerp(vec3(1.0, 0.70, 0.45), low), SKY_IN * day * (1.0 - 0.3 * rain))
        } else {
            (vec3(0.50, 0.60, 1.0), MOON_IN * (1.0 - rain))
        };
        if strength > 0.003 {
            let width = w.width * 1.4;
            out.push(Patch { origin: w.at - w.along * width / 2.0, u: w.along * width, v: w.inward * 52.0, color: sky, strength: (strength * w.strength).min(1.0), soft: 0.35, direct: false, window: k });
        }
        // The sun's patch: the opening's corners along the rays to the floor.
        let Some((s, power)) = sun else { continue };
        let travel = -vec2(s.x, s.z) / s.y;
        if travel.dot(w.inward) <= 0.05 * travel.length() {
            continue;
        }
        // (Stopped where its room ends along the rays, then a little up the wall.)
        let dir = travel.normalize_or_zero();
        let mut room_end = REACH;
        if let Some(room) = w.room {
            let mut d = 8.0;
            while d < REACH {
                if rooms.at(w.at + w.inward * 4.0 + dir * d) != Some(room) {
                    break;
                }
                d += 8.0;
            }
            room_end = (d + UP_THE_WALL).min(REACH);
        }
        let far = (travel * w.top).length();
        let k_len = if far > room_end { room_end / far } else { 1.0 };
        let t = travel * k_len;
        let a = w.at - w.along * w.width / 2.0;
        let color = vec3(1.0, 0.95, 0.84).lerp(vec3(1.0, 0.58, 0.30), (low * 1.2).min(1.0));
        let strength = SUN_IN * w.strength * power.sqrt() * (1.0 - 0.85 * rain);
        if strength > 0.003 {
            out.push(Patch { origin: a + t * w.sill, u: w.along * w.width, v: t * (w.top - w.sill), color, strength: strength.min(1.0), soft: 0.12, direct: true, window: k });
        }
    }
    out
}

/// How many tiles beyond a room's far sides (north, west) its fill of daylight reaches: the ground
/// the light map lights the far walls' faces by, up to their tops (a round tower's ring is thick).
const BEYOND: i32 = 3;

/// A room's fill of daylight: rectangles of the ground (its tiles, and [`BEYOND`] tiles beyond its far
/// sides for the walls the light map lights by the ground behind them) and their colour with its
/// strength in the alpha. By day as strong as its windows let in, warm at dusk, none at night.
pub fn fills(windows: &[Window], rooms: &Rooms, hour: f32, rain: f32) -> Vec<(Rect, Color)> {
    let day = super::lighting::daylight(hour);
    if day <= 0.01 {
        return Vec::new();
    }
    let ts = crate::project::TILE_SIZE as f32;
    let low = low_light(hour);
    let color = vec3(1.0, 0.97, 0.92).lerp(vec3(1.0, 0.72, 0.45), low);
    let mut out = Vec::new();
    for room in 1..=rooms.count {
        let let_in: f32 = windows.iter().filter(|w| w.room == Some(room)).map(|w| w.strength).sum();
        if let_in <= 0.0 {
            continue;
        }
        let strength = room_fill(let_in) * day * (1.0 - 0.35 * rain.clamp(0.0, 1.0));
        let c = Color::new(color.x, color.y, color.z, strength);
        // (Beyond: every tile up to [`BEYOND`] north and west of one of the room's that isn't the
        // room's, once. A wall's face is lit by the ground seen behind it, up and to the north-west
        // in the picture: along a round room's curve, tiles only north or only west of the room's
        // left gaps, and its far wall stood in light and dark wedges, as if seen through.)
        let mut beyond = std::collections::BTreeSet::new();
        for (y, x0, n) in rooms.runs(room) {
            out.push((Rect::new(x0 as f32 * ts, y as f32 * ts, n as f32 * ts, ts), c));
            for x in x0..x0 + n {
                let (x, y) = (x as i32, y as i32);
                for (dx, dy) in (0..=BEYOND).flat_map(|dx| (0..=BEYOND).map(move |dy| (dx, dy))).filter(|d| *d != (0, 0)) {
                    if rooms.tile(x - dx, y - dy) != Some(room) {
                        beyond.insert((y - dy, x - dx));
                    }
                }
            }
        }
        out.extend(beyond.into_iter().map(|(y, x)| (Rect::new(x as f32 * ts, y as f32 * ts, ts, ts), c)));
    }
    out
}

/// How strongly a room is lit through by day by windows letting in `let_in` together (0..1 over
/// the fill): one window a little, more up to a third, so that the sun's patches stand out.
pub fn room_fill(let_in: f32) -> f32 {
    (0.10 + 0.06 * let_in).min(0.34)
}

/// The light a room's floor has where nothing else lights it: the fill with its windows' daylight
/// ([`fills`]) over it. `None`: no room, or no daylight.
pub fn fill_of(windows: &[Window], room: Option<u16>, hour: f32, rain: f32) -> Color {
    let f = super::lighting::INDOOR_FILL;
    let base = Color::new(f.x, f.y, f.z, 1.0);
    let Some(room) = room else { return base };
    let day = super::lighting::daylight(hour);
    let let_in: f32 = windows.iter().filter(|w| w.room == Some(room)).map(|w| w.strength).sum();
    if day <= 0.01 || let_in <= 0.0 {
        return base;
    }
    let s = room_fill(let_in) * day * (1.0 - 0.35 * rain.clamp(0.0, 1.0));
    let c = vec3(1.0, 0.97, 0.92).lerp(vec3(1.0, 0.72, 0.45), low_light(hour));
    let out = f.lerp(c, s);
    Color::new(out.x, out.y, out.z, 1.0)
}

/// What casts the shadows of the nearest lights inside: a lamp (where it shines from and how far)
/// or a window's sun patch (its index among the patches, the sun's direction, the ground its light
/// crosses and how high it reaches).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Caster {
    Lamp { under: Vec2, height: f32, radius: f32 },
    Window { patch: usize, sun: Vec3, region: Rect, top: f32 },
}

/// How many lights cast shadows inside at most (the user's choice: the nearest one or two).
pub const CASTERS: usize = 2;

/// How far from the hero a lamp casts at most, in its reaches.
pub const NEAR: f32 = 3.0;

/// A lamp's light stands at two thirds of its picture's height (`lighting::Light::of`), among its
/// own arms and shade: its shadows are cast from just over its top instead, so the lamp itself
/// casts none across the room.
pub const OVER_THE_LAMP: f32 = 1.6;

/// The lights whose shadows are drawn: of the lamps that stand still (`lamps`: the ground point
/// under each, its height and reach in world pixels) and the windows' sun patches, the nearest
/// [`CASTERS`] to `hero` as their reach counts (a lamp's distance by its reach, up to [`NEAR`] of
/// it, so the lamps lighting what is round the hero; a patch within a tile and a half of it).
pub fn casters(hero: Vec2, lamps: &[(Vec2, f32, f32)], windows: &[Window], patches: &[Patch], hour: f32) -> Vec<Caster> {
    let mut near: Vec<(f32, Caster)> = Vec::new();
    for &(under, height, radius) in lamps {
        if height < 6.0 || radius < 32.0 {
            continue;
        }
        let d = hero.distance(under) / radius;
        if d < NEAR {
            near.push((d, Caster::Lamp { under, height: height * OVER_THE_LAMP, radius: radius.min(6.0 * 32.0) }));
        }
    }
    if let Some((s, _)) = sun(hour) {
        for (k, p) in patches.iter().enumerate().filter(|(_, p)| p.direct) {
            let b = p.bounds();
            let reach = (b.w.max(b.h) / 2.0 + 48.0).max(1.0);
            let d = hero.distance(p.center()) / reach;
            if d < 1.0 {
                let w = &windows[p.window];
                let region = Rect::new(b.x.min(w.at.x) - 48.0, b.y.min(w.at.y) - 48.0, b.w.max(1.0) + 96.0, b.h.max(1.0) + 96.0);
                near.push((d, Caster::Window { patch: k, sun: s, region, top: w.top + 8.0 }));
            }
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(CASTERS).map(|(_, c)| c).collect()
}

/// The picture a patch is drawn with in the light map: white, its edges soft (`soft` of its size
/// at each side, as the scene's shader has them: smoothstep), a window's mullions across it.
pub fn patch_picture(soft: f32, bars: bool) -> Image {
    const N: u16 = 64;
    let mut img = Image::gen_image_color(N, N, Color::new(1.0, 1.0, 1.0, 0.0));
    let edge = |x: f32| {
        let s = |a: f32| {
            let t = (a / soft.max(1e-3)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        s(x) * s(1.0 - x)
    };
    for y in 0..N {
        for x in 0..N {
            let (u, v) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
            let mut a = edge(u) * edge(v);
            // (A cross of mullions, a little soft.)
            if bars && ((u - 0.5).abs() < 0.025 || (v - 0.5).abs() < 0.03) {
                a *= 0.45;
            }
            img.set_pixel(x as u32, y as u32, Color::new(1.0, 1.0, 1.0, a));
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: f32 = 32.0;

    /// A room of tiles 1..=8 x 2..=7 closed by thin walls, as in `rooms`' tests.
    fn room() -> Rooms {
        let mut walls: Vec<Rect> = (1..9).map(|x| Rect::new(x as f32 * T, 2.0 * T - 8.0, T, 8.0)).collect();
        walls.extend((2..8).map(|y| Rect::new(T - 8.0, y as f32 * T, 8.0, T)));
        walls.extend((2..8).map(|y| Rect::new(9.0 * T - 8.0, y as f32 * T, 8.0, T)));
        walls.extend((1..9).map(|x| Rect::new(x as f32 * T, 8.0 * T, T, 8.0)));
        Rooms::from_walls(11, 10, T, &walls)
    }

    fn south_window(rooms: &Rooms) -> Window {
        let p = PropDef { id: "window".into(), hitbox: [40.0, 12.0], window: 1.0, ..Default::default() };
        // On the south wall at tile 4, its hitbox round the wall piece.
        window_of(&p, Facing::Down, vec2(4.5 * T, 8.0 * T + 10.0), Some((14.0, 40.0)), rooms).unwrap()
    }

    #[test]
    fn a_window_knows_its_room_and_the_sun_patch_follows_the_hour() {
        let rooms = room();
        assert_eq!(rooms.count, 1);
        let w = south_window(&rooms);
        assert_eq!((w.inward, w.room), (vec2(0.0, -1.0), Some(1)), "{w:?}");
        // No window: none.
        assert!(window_of(&PropDef::default(), Facing::Down, Vec2::ZERO, None, &rooms).is_none());
        let at = |hour: f32| patches(std::slice::from_ref(&w), &rooms, hour, 0.0);
        let direct = |hour: f32| at(hour).into_iter().find(|p| p.direct);
        // By day a south window takes the sun: its patch lies north of it, in the room.
        let ten = direct(10.0).expect("the sun at ten");
        let two = direct(14.0).expect("the sun at two");
        for p in [ten, two] {
            assert!(p.center().y < w.at.y && rooms.at(p.center()) == Some(1), "{p:?}");
            assert!((p.u.length() - w.width).abs() < 1e-3, "as wide as the opening");
        }
        // In the morning the sun is in the south-east: the patch falls west of the window, in the
        // afternoon east of it.
        assert!(ten.center().x < w.at.x - 4.0 && two.center().x > w.at.x + 4.0, "{:?} {:?}", ten.center(), two.center());
        // Later in the day it is longer and warmer.
        let late = direct(18.5).expect("the low sun");
        assert!(late.v.length() > two.v.length() && late.color.z < two.color.z, "{late:?} {two:?}");
        // It never leaves its room by more than a little way up the wall.
        assert!(late.v.length() + (late.origin - w.at).length() <= REACH + 1.0);
        // At night no sun and only a faint band of moonlight; at noon the sky's band too.
        assert!(direct(23.0).is_none());
        assert!(at(23.0).iter().all(|p| p.strength <= MOON_IN + 1e-4));
        assert!(at(12.0).iter().any(|p| !p.direct && p.strength > 0.2));
        // Rain dims the sun most.
        let wet = patches(std::slice::from_ref(&w), &rooms, 14.0, 1.0).into_iter().find(|p| p.direct).unwrap();
        assert!(wet.strength < two.strength * 0.2);
    }

    #[test]
    fn a_north_window_gets_no_sun_and_its_room_is_lit_by_day() {
        let rooms = room();
        let p = PropDef { id: "window".into(), hitbox: [40.0, 12.0], window: 1.0, ..Default::default() };
        let w = window_of(&p, Facing::Down, vec2(4.5 * T, 2.0 * T), None, &rooms).unwrap();
        assert_eq!((w.inward, w.room), (vec2(0.0, 1.0), Some(1)));
        for hour in [8.0, 12.0, 16.0] {
            assert!(patches(std::slice::from_ref(&w), &rooms, hour, 0.0).iter().all(|p| !p.direct), "{hour}");
        }
        // The room: lit by day, dark at night; a room without windows never.
        let ws = vec![w];
        assert!(!fills(&ws, &rooms, 12.0, 0.0).is_empty());
        assert!(fills(&ws, &rooms, 23.0, 0.0).is_empty());
        assert!(fills(&[], &rooms, 12.0, 0.0).is_empty());
        let noon = fill_of(&ws, Some(1), 12.0, 0.0);
        let night = fill_of(&ws, Some(1), 23.0, 0.0);
        assert!(noon.r > 0.25 && (night.r - super::super::lighting::INDOOR_FILL.x).abs() < 1e-6, "{noon:?} {night:?}");
    }

    #[test]
    fn a_round_rooms_windows_light_its_room() {
        // The wizard's tower's ground floor: a round room 12 tiles across on a 14 x 14 map, its
        // doorway to the south, a window to the north and one to the west.
        use crate::defs::{BuildingShape, Opening};
        let shape = BuildingShape {
            round: true,
            room_wall: 16.0,
            height: 48.0,
            openings: vec![Opening { size: [64.0, 40.0], ..Default::default() }, Opening { size: [24.0, 24.0], sill: 20.0, angle: 180.0, ..Default::default() }, Opening { size: [24.0, 24.0], sill: 20.0, angle: 270.0, ..Default::default() }],
            ..Default::default()
        };
        let p = PropDef { id: "round_room".into(), hitbox: [384.0, 384.0], building: Some(shape), ..Default::default() };
        let mut db = crate::defs::Database { props: vec![p], ..Default::default() };
        db.reindex();
        let mut map = crate::map::Map::new("tower", 14, 14);
        map.decor_defs.push("round_room".into());
        map.decor.push(crate::decor::Decor { def: 0, x: 7 * 32, y: 13 * 32, flip: false, state: 0, layer: crate::decor::DecorLayer::Sorted, angle: 0 });
        let rooms = Rooms::of(&map, &db);
        assert_eq!(rooms.count, 1, "the inside of the ring is a room");
        let ws = ring_windows(&map, &db, &rooms);
        assert_eq!(ws.len(), 2, "the doorway is no window: {ws:?}");
        let (north, west) = (&ws[0], &ws[1]);
        assert!(north.inward.distance(vec2(0.0, 1.0)) < 1e-3 && north.at.y < 2.0 * T, "{north:?}");
        assert!(west.inward.distance(vec2(1.0, 0.0)) < 1e-3 && west.at.x < 2.0 * T, "{west:?}");
        assert!(ws.iter().all(|w| w.room == Some(1) && (w.sill, w.top, w.width) == (20.0, 44.0, 24.0)), "{ws:?}");
        // By day the room is lit through them; in the evening the low sun in the west comes in by
        // the west window.
        let lit = fills(&ws, &rooms, 12.0, 0.0);
        assert!(!lit.is_empty());
        assert!(patches(&ws, &rooms, 18.5, 0.0).iter().any(|p| p.direct && p.window == 1 && rooms.at(p.center()) == Some(1)));
        // Beyond the curve's far side (the ground the far wall is lit by) the fill has no gaps:
        // every tile up to three north and west of one of the room's is lit, once.
        let covered = |x: i32, y: i32| lit.iter().filter(|(r, _)| r.contains(vec2((x as f32 + 0.5) * T, (y as f32 + 0.5) * T))).count();
        for y in 0..14 {
            for x in 0..14 {
                if rooms.tile(x, y) == Some(1) {
                    for (dx, dy) in [(0, 1), (0, 3), (1, 0), (3, 0), (1, 1), (2, 3), (3, 3)] {
                        assert_eq!(covered(x - dx, y - dy), 1, "{},{} beyond {x},{y}", x - dx, y - dy);
                    }
                }
            }
        }
    }

    #[test]
    fn the_nearest_one_or_two_lights_cast() {
        let rooms = room();
        let w = south_window(&rooms);
        let ps = patches(std::slice::from_ref(&w), &rooms, 14.0, 0.0);
        let lamps = [(vec2(100.0, 100.0), 40.0, 96.0), (vec2(140.0, 100.0), 40.0, 96.0), (vec2(400.0, 100.0), 40.0, 96.0), (vec2(110.0, 110.0), 2.0, 96.0)];
        let c = casters(vec2(120.0, 100.0), &lamps, std::slice::from_ref(&w), &ps, 14.0);
        assert_eq!(c.len(), 2);
        assert!(matches!(c[0], Caster::Lamp { under, .. } if under == vec2(140.0, 100.0) || under == vec2(100.0, 100.0)));
        // Standing in the sun's patch: the window casts.
        let at = ps.iter().find(|p| p.direct).unwrap().center();
        let c = casters(at, &[], std::slice::from_ref(&w), &ps, 14.0);
        assert!(matches!(c.as_slice(), [Caster::Window { .. }]), "{c:?}");
        // At night none from it.
        assert!(casters(at, &[], std::slice::from_ref(&w), &patches(std::slice::from_ref(&w), &rooms, 23.0, 0.0), 23.0).is_empty());
    }
}
