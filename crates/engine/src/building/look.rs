//! What one building looks like ([`Look`]): its style ([`BuildingStyleDef`]) with everything the style leaves open chosen
//! from a seed, the place it stands at ([`seed`]).

use super::atlas::Pic;
use super::field::hash;
use super::*;
use crate::defs::{Opening, StylePart, TimberFrame};

/// The seed of building prop `prop` standing at `feet` (None: a picture of the prop itself): the same place gives the same
/// house, another place another.
pub fn seed(prop: &str, feet: Option<Vec2>) -> u32 {
    let at = feet.map_or([0u8; 8], |f| {
        let (x, y) = ((f.x.round() as i32).to_le_bytes(), (f.y.round() as i32).to_le_bytes());
        [x[0], x[1], x[2], x[3], y[0], y[1], y[2], y[3]]
    });
    prop.bytes().chain(at).fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

/// The style building `shape` names, among `db`'s (None: it names none, or one there isn't).
pub fn style_of<'a>(db: &'a Database, shape: &BuildingShape) -> Option<&'a BuildingStyleDef> {
    (!shape.style.is_empty()).then(|| db.building_style(&shape.style)).flatten()
}

/// Whether building `shape` shows its own roof picture and not one of its style's: it names one, or the style has none.
fn own_roof(shape: &BuildingShape, style: &BuildingStyleDef) -> bool {
    !shape.roof_picture.is_empty() || style.roofs.is_empty()
}

/// The upper storey needs this much wall above where it begins (units).
const STOREY: f32 = 26.0 / U;

/// How a building looks: its style with what it leaves open chosen.
pub(super) struct Look {
    pub(super) seed: u32,
    pub(super) uneven: f32,
    pub(super) style: BuildingStyleDef,
    /// Built as the straight box it is: no style, no unevenness (and round rooms, roofs alone).
    pub(super) plain: bool,
    pub(super) wall: TextureRef,
    pub(super) roof: TextureRef,
    pub(super) gable: TextureRef,
    /// The wall from the upper storey up ([`Look::upper_from`]); empty = as below.
    pub(super) upper: TextureRef,
    /// Where the upper storey begins (units); None without one.
    pub(super) upper_from: Option<f32>,
    /// Where the upper storey begins and how far it stands out (units).
    pub(super) storey: Option<(f32, f32)>,
    pub(super) patch: TextureRef,
    pub(super) shutters: TextureRef,
    pub(super) frame: TimberFrame,
    pub(super) stones: f32,
    pub(super) corner_stones: bool,
    pub(super) buttresses: bool,
    pub(super) ivy: bool,
    pub(super) frames: bool,
    pub(super) dormers: usize,
    /// The turret's radius at the south-east corner (units).
    pub(super) turret: Option<f32>,
    /// The window standing out as a bay, by its place among the openings.
    pub(super) bay: Option<usize>,
    pub(super) porch: bool,
    pub(super) chimneys: f32,
}

/// How high a turret begins, as a share of the walls' height.
pub(super) const TURRET_FROM: f32 = 0.62;

impl Look {
    pub(super) fn of(shape: &BuildingShape, hitbox: [f32; 2], style: Option<&BuildingStyleDef>, seed: u32) -> Look {
        let def = style.cloned().unwrap_or_default();
        let with = |p: StylePart| !shape.without.contains(&p);
        let chance = |salt: i32, share: f32| (hash(salt, 11, 5, seed) + 1.0) / 2.0 < share;
        let pick = |salt: i32, list: &[TextureRef]| -> TextureRef {
            let k = ((hash(salt, 2, 9, seed) + 1.0) / 2.0 * list.len() as f32) as usize;
            list.get(k.min(list.len().saturating_sub(1))).cloned().unwrap_or_default()
        };
        let alone = !shape.walls || shape.is_room();
        let uneven = if alone { 0.0 } else { shape.uneven.unwrap_or(def.uneven).clamp(0.0, 2.0) };
        let h = shape.height.max(8.0) / U;
        let single = shape.joins.is_empty() && !shape.round && !alone;
        let upper_from = (single && def.storey_from > 0.0 && h - def.storey_from / U >= STOREY && !matches!(roof_of(shape), RoofKind::Shed)).then_some(def.storey_from / U);
        let storey = upper_from.filter(|_| def.storey_out > 0.0 && with(StylePart::Storey)).map(|y| (y, def.storey_out / U));
        let own = !with(StylePart::Walls);
        let wall = if own || def.walls.is_empty() { shape.wall.clone() } else { pick(1, &def.walls) };
        let upper = if own || def.upper_walls.is_empty() { TextureRef::default() } else { pick(2, &def.upper_walls) };
        let gable = if !upper.is_empty() { upper.clone() } else if own || def.walls.is_empty() { shape.gable.clone() } else { wall.clone() };
        // (A roof the building names is its own; the style's are for those that name none.)
        let roof = if own_roof(shape, &def) { shape.roof_picture.clone() } else { pick(3, &def.roofs) };
        let (w, d) = (hitbox[0] / U, hitbox[1] / U);
        let pitched = matches!(roof_of(shape), RoofKind::Gable | RoofKind::Hip) && shape.pitch > 0.3;
        let long = hitbox[0].max(hitbox[1]);
        let turret = (single && pitched && w >= 3.9 && d >= 3.9 && h > 1.9 && with(StylePart::Turret) && chance(4, def.turrets)).then_some((w * 0.16).clamp(0.6, 0.82));
        let mut out = Look {
            seed,
            uneven,
            plain: alone || (style.is_none() && uneven == 0.0),
            wall,
            roof,
            gable,
            upper,
            upper_from,
            storey,
            patch: if with(StylePart::Patches) { pick(5, &def.patches) } else { TextureRef::default() },
            shutters: if with(StylePart::Shutters) { pick(6, &def.shutters) } else { TextureRef::default() },
            frame: if with(StylePart::Frame) && !alone && !shape.round { def.frame } else { TimberFrame::None },
            stones: if with(StylePart::Stones) { def.foot_stones.clamp(0.0, 1.0) } else { 0.0 },
            corner_stones: def.corner_stones && with(StylePart::Stones),
            buttresses: with(StylePart::Stones) && single && chance(7, def.buttresses),
            ivy: with(StylePart::Ivy) && !def.ivy_picture.is_empty() && chance(8, def.ivy),
            frames: with(StylePart::Shutters) && !def.framed.is_empty(),
            dormers: if with(StylePart::Dormers) && single && pitched && def.dormers > 0.0 && !def.window.is_empty() { (long / def.dormers.max(48.0)).round() as usize } else { 0 },
            turret,
            bay: None,
            porch: with(StylePart::Porch) && single && chance(9, def.porches),
            chimneys: if with(StylePart::Chimneys) && !alone { def.chimneys.max(0.0) } else { 0.0 },
            style: def,
        };
        // (A bay on a window of the walls the view shows, an upper one first.)
        if with(StylePart::BayWindow) && single && chance(10, out.style.bay_windows) {
            let fits = |o: &Opening| o.sill >= 26.0 && o.size[0] <= 34.0 && o.sill + o.size[1] < shape.height - 6.0 && matches!(o.side, WallSide::South | WallSide::East);
            let mut can: Vec<usize> = (0..shape.openings.len()).filter(|&i| fits(&shape.openings[i]) && !out.hides(shape, hitbox, &shape.openings[i])).collect();
            can.sort_by_key(|&i| (shape.openings[i].sill < 44.0, (hash(i as i32, 4, 4, seed) * 1e6) as i32));
            // (With room for its sides.)
            out.bay = can.into_iter().find(|&i| {
                let o = &shape.openings[i];
                let half = o.size[0] / 2.0 + 9.0;
                let len = if o.side == WallSide::South { hitbox[0] } else { hitbox[1] };
                o.at - half > 4.0 && o.at + half < len - 4.0 && shape.openings.iter().enumerate().all(|(k, q)| k == i || q.side != o.side || (q.at - o.at).abs() > half + q.size[0] / 2.0 || q.sill > o.sill + o.size[1] + 10.0 || q.sill + q.size[1] < o.sill - 12.0)
            });
        }
        out
    }

    /// Whether opening `o` lies behind the turret (nothing of it is built).
    pub(super) fn hides(&self, shape: &BuildingShape, hitbox: [f32; 2], o: &Opening) -> bool {
        let Some(r) = self.turret else { return false };
        let len = match o.side {
            WallSide::South => hitbox[0],
            WallSide::East => hitbox[1],
            _ => return false,
        };
        o.at + o.size[0] / 2.0 > len - (r + 0.35) * U && o.sill + o.size[1] > shape.height * TURRET_FROM - 24.0
    }

    /// The pictures of the building that looks so, in the order of its cells: [`CELLS`], its openings, its chimneys, its
    /// parts ([`parts::Cells`]); with where its openings', its chimneys' and its parts' begin.
    pub(super) fn pictures(&self, shape: &BuildingShape) -> (Vec<Pic>, usize, usize, usize) {
        let s = &self.style;
        let first = |a: &TextureRef, b: &TextureRef| if a.is_empty() { b.clone() } else { a.clone() };
        let mut out = vec![wall_pic(&self.wall), roof_pic(&self.roof), wall_pic(&first(&self.gable, &self.wall)), Pic::of(&shape.base, [128, 124, 118, 255], true), trim_pic(shape, s, &self.roof), Pic::of(&TextureRef::default(), [46, 40, 36, 255], true)];
        let openings = out.len();
        out.extend(shape.openings.iter().map(opening_pic));
        let chimneys = out.len();
        out.extend(shape.chimneys.iter().map(|c| chimney_pic(&c.picture)));
        let parts = out.len();
        if !self.plain {
            out.extend([part_pic(&s.timber), part_pic(&s.stone), part_pic(&self.shutters), cut_out(&s.ivy_picture), cut_out(&self.patch), part_pic(&first(&s.trim, &s.timber)), cut_out(&s.window), wall_pic(&first(&self.upper, &self.wall))]);
        }
        (out, openings, chimneys, parts)
    }
}

fn wall_pic(sp: &TextureRef) -> Pic {
    Pic::of(sp, [205, 192, 168, 255], true)
}
fn roof_pic(sp: &TextureRef) -> Pic {
    Pic::of(sp, [150, 72, 52, 255], true)
}
fn trim_pic(shape: &BuildingShape, style: &BuildingStyleDef, roof: &TextureRef) -> Pic {
    match [&shape.trim, &style.trim, &style.timber].into_iter().find(|t| !t.is_empty()) {
        Some(t) => part_pic(t),
        None => Pic { dark: true, ..Pic::of(roof, [110, 60, 45, 255], true) },
    }
}
fn opening_pic(o: &Opening) -> Pic {
    Pic::of(&o.picture, [72, 52, 36, 255], false)
}
fn chimney_pic(sp: &TextureRef) -> Pic {
    Pic::of(sp, [140, 130, 122, 255], true)
}
fn part_pic(sp: &TextureRef) -> Pic {
    Pic::of(sp, [110, 84, 60, 255], true)
}
fn cut_out(sp: &TextureRef) -> Pic {
    Pic::of(sp, [90, 100, 70, 255], false)
}

/// Every entry building `shape` of style `style` can show, whatever its place chooses.
pub(super) fn every_picture(shape: &BuildingShape, style: Option<&BuildingStyleDef>) -> Vec<Pic> {
    let mut out: Vec<Pic> = Vec::new();
    let mut add = |p: Pic| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    let def = style.cloned().unwrap_or_default();
    let alone = !shape.walls || shape.is_room();
    let own_walls = def.walls.is_empty() || shape.without.contains(&StylePart::Walls);
    let walls: Vec<&TextureRef> = if own_walls { vec![&shape.wall] } else { def.walls.iter().collect() };
    let roofs: Vec<&TextureRef> = if own_roof(shape, &def) { vec![&shape.roof_picture] } else { def.roofs.iter().collect() };
    walls.into_iter().chain(Some(&shape.gable).filter(|g| !g.is_empty())).for_each(|w| add(wall_pic(w)));
    for r in roofs {
        add(roof_pic(r));
        add(trim_pic(shape, &def, r));
    }
    add(Pic::of(&shape.base, [128, 124, 118, 255], true));
    add(Pic::of(&TextureRef::default(), [46, 40, 36, 255], true));
    shape.openings.iter().for_each(|o| add(opening_pic(o)));
    shape.chimneys.iter().for_each(|c| add(chimney_pic(&c.picture)));
    if !alone {
        if !shape.without.contains(&StylePart::Walls) {
            def.upper_walls.iter().for_each(|w| add(wall_pic(w)));
        }
        let none = TextureRef::default();
        let trim = if def.trim.is_empty() { &def.timber } else { &def.trim };
        for p in [&def.timber, &def.stone, trim].into_iter().chain(&def.shutters).chain([&none]) {
            add(part_pic(p));
        }
        for p in [&def.ivy_picture, &def.window].into_iter().chain(&def.patches).chain([&none]) {
            add(cut_out(p));
        }
    }
    out
}
