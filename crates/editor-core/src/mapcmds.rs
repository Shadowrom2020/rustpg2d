//! The map view's operations as commands ([`crate::commands::COMMANDS`], the group `map.`): what
//! its tools, the Outliner and the Inspector do, by tiles and by name, for the palette, the
//! editor script and agents. Each is a thin wrapper over [`crate::mapedit`] / [`crate::build`]
//! on the map being worked on, and its step keeps the name that function gives it (*Place
//! Chest*, not the command's title).
//!
//! What a command works on is named by words (`THING`):
//! - `e12` a placed thing by its number, `z3` a zone by its number;
//! - a name: the placed thing or zone called so;
//! - `X,Y`: what stands on that tile (a thing, else scenery);
//! - `PROP@X,Y`: the scenery of that prop standing on that tile;
//! - `X,Y+WxH`: a region of tiles (copy, cut, delete);
//! - no word at all: what is selected (the map view's first selected thing).

use gfx::math::{vec2, Rect, Vec2};
use rustpg_engine::decor::DecorLayer;
use rustpg_engine::map::ZoneKind;
use rustpg_engine::refactor::RefKind;

use crate::mapedit::{entity_kind, Brush, Snap, Spot};
use crate::workspace::{Selection, Workspace};

type Out = Result<String, String>;

/// The name of the map being worked on.
fn map_name(ws: &Workspace) -> Result<String, String> {
    if !ws.project_open {
        return Err("no project is open".into());
    }
    ws.doc.as_ref().map(|d| d.map.name.clone()).ok_or_else(|| "no map is open (map.open NAME)".into())
}

fn word<'a>(a: &'a [String], k: usize, what: &str) -> Result<&'a str, String> {
    a.get(k).map(String::as_str).filter(|w| !w.is_empty()).ok_or_else(|| format!("which {what}?"))
}

fn num<T: std::str::FromStr>(a: &[String], k: usize, what: &str) -> Result<T, String> {
    let w = word(a, k, what)?;
    w.parse().map_err(|_| format!("{w} isn't a number ({what})"))
}

/// A tile's two words (`x`, `y`) from word `k` on.
fn tile(a: &[String], k: usize) -> Result<(i32, i32), String> {
    Ok((num(a, k, "x")?, num(a, k + 1, "y")?))
}

/// The middle of tile `t` in world pixels (where a click on it lands).
fn middle(ws: &Workspace, t: (f32, f32)) -> Vec2 {
    let ts = ws.ts();
    vec2((t.0 + 0.5) * ts, (t.1 + 0.5) * ts)
}

/// A point in tiles (fractions allowed: `3.5`), as the middle of a tile for whole numbers.
fn point(ws: &Workspace, a: &[String], k: usize) -> Result<Vec2, String> {
    let (x, y): (f32, f32) = (num(a, k, "x")?, num(a, k + 1, "y")?);
    Ok(middle(ws, (x, y)))
}

/// A place for feet from word `k` on (0.42): `X Y` in tiles, whole numbers the middle of that tile
/// ([`Snap::Own`]: a thing goes onto the tile grid, scenery onto its prop's grid), fractions the point there as [`point`] reads it and
/// pixels as `NNpx` (both free, to the pixel). The tile it is on comes with it.
fn feet_point(ws: &Workspace, a: &[String], k: usize) -> Result<(Vec2, Snap, (i32, i32)), String> {
    let ts = ws.ts();
    let one = |k: usize, what: &str| -> Result<(f32, bool), String> {
        let w = word(a, k, what)?;
        if let Some(px) = w.strip_suffix("px") {
            return px.parse::<f32>().map(|v| (v, true)).map_err(|_| format!("{w} isn't a number of pixels ({what})"));
        }
        let v: f32 = w.parse().map_err(|_| format!("{w} isn't a number ({what})"))?;
        Ok(((v + 0.5) * ts, v.fract() != 0.0))
    };
    let ((x, fx), (y, fy)) = (one(k, "x")?, one(k + 1, "y")?);
    let at = vec2(x, y);
    let tile = ((x / ts).floor() as i32, ((y - 0.5) / ts).floor() as i32);
    Ok((at, if fx || fy { Snap::Free } else { Snap::Own }, tile))
}

/// A distance in tiles (fractions allowed) or pixels (`NNpx`), as tiles.
fn tiles_or_px(ws: &Workspace, a: &[String], k: usize, what: &str) -> Result<f32, String> {
    let w = word(a, k, what)?;
    match w.strip_suffix("px") {
        Some(px) => px.parse::<f32>().map(|v| v / ws.ts()).map_err(|_| format!("{w} isn't a number of pixels ({what})")),
        None => w.parse().map_err(|_| format!("{w} isn't a number ({what})")),
    }
}

/// The tile of `X,Y`.
fn pair(w: &str) -> Option<(i32, i32)> {
    let (x, y) = w.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// One thing named by a word (see the module's words).
fn thing(ws: &Workspace, w: &str) -> Result<Selection, String> {
    let ts = ws.ts();
    let map = &ws.doc.as_ref().ok_or("no map is open")?.map;
    let feet = |x: f32, y: f32| rustpg_engine::grid::feet_tile(vec2(x, y), ts);
    // A region: X,Y+WxH.
    if let Some((at, size)) = w.split_once('+') {
        let ((x, y), (sw, sh)) = (pair(at).ok_or_else(|| format!("{w}: X,Y+WxH"))?, size.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).ok_or_else(|| format!("{w}: X,Y+WxH"))?);
        if x < 0 || y < 0 || sw == 0 || sh == 0 || x as u32 + sw > map.width || y as u32 + sh > map.height {
            return Err(format!("{w} isn't on the map ({} x {} tiles)", map.width, map.height));
        }
        return Ok(Selection::Region((x as u32, y as u32, sw, sh)));
    }
    // Scenery of a prop on a tile: PROP@X,Y.
    if let Some((prop, at)) = w.split_once('@') {
        let t = pair(at).ok_or_else(|| format!("{w}: PROP@X,Y"))?;
        return map.decor.iter().find(|d| map.decor_defs.get(d.def as usize).is_some_and(|p| p == prop) && feet(d.x as f32, d.y as f32) == t).map(|d| Selection::Scenery(*d)).ok_or_else(|| format!("no {prop} stands on {}, {} as scenery", t.0, t.1));
    }
    // What stands on a tile: X,Y.
    if let Some(t) = pair(w) {
        if let Some(e) = map.entities.iter().find(|e| feet(e.x, e.y) == t) {
            return Ok(Selection::Entity(e.uid));
        }
        return map.decor.iter().rev().find(|d| feet(d.x as f32, d.y as f32) == t).map(|d| Selection::Scenery(*d)).ok_or_else(|| format!("nothing stands on {}, {}", t.0, t.1));
    }
    let by_number = |prefix: char| w.strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok());
    if let Some(uid) = by_number('e').filter(|u| map.entity(*u).is_some()) {
        return Ok(Selection::Entity(uid));
    }
    if let Some(uid) = by_number('z').filter(|u| map.zones.iter().any(|z| z.uid == *u)) {
        return Ok(Selection::Zone(uid));
    }
    ws.find_object(w).ok_or_else(|| format!("{} has nothing called \"{w}\" (e12, z3, a name, X,Y or PROP@X,Y)", map.name))
}

/// The things the words from `k` on name; none: what is selected.
fn things(ws: &Workspace, a: &[String], k: usize) -> Result<Vec<Selection>, String> {
    map_name(ws)?;
    let words = &a[k.min(a.len())..];
    if words.is_empty() {
        return match ws.sel {
            Selection::None => Err("nothing is selected: name what (e12, z3, a name, X,Y, PROP@X,Y)".into()),
            s => Ok(vec![s]),
        };
    }
    words.iter().map(|w| thing(ws, w)).collect()
}

/// One placed thing (by number).
fn one_entity(ws: &Workspace, a: &[String], k: usize) -> Result<u32, String> {
    match things(ws, &a[..(k + 1).min(a.len())], k)?.as_slice() {
        [Selection::Entity(uid)] => Ok(*uid),
        _ => Err("that is no placed thing (a character, prop or item)".into()),
    }
}

/// The material word: an id, or `erase` / `-` for no ground.
fn material(ws: &mut Workspace, w: &str) -> Result<u8, String> {
    ws.ground_value(if w == "erase" || w == "-" { "" } else { w })
}

fn said_painted(ws: &mut Workspace, cells: Vec<(i32, i32, u8)>, value: u8) -> Out {
    match ws.ground_commit(cells, value) {
        0 => Ok("Nothing changed: the ground there is so already".into()),
        n => Ok(format!("Painted {}", crate::words::count_of(n, "cell"))),
    }
}

fn layer(w: Option<&String>) -> Result<Option<DecorLayer>, String> {
    match w.map(String::as_str) {
        None | Some("") => Ok(None),
        Some("flat") => Ok(Some(DecorLayer::Flat)),
        Some("sorted" | "standing") => Ok(Some(DecorLayer::Sorted)),
        Some("above") => Ok(Some(DecorLayer::Above)),
        Some(o) => Err(format!("{o}: flat, sorted or above")),
    }
}

/// A rectangle of tiles `x y w h` from word `k` on, in world pixels.
fn rect(ws: &Workspace, a: &[String], k: usize) -> Result<Rect, String> {
    let ts = ws.ts();
    let (x, y): (i32, i32) = tile(a, k)?;
    let (w, h): (u32, u32) = (num(a, k + 2, "width")?, num(a, k + 3, "height")?);
    if w == 0 || h == 0 {
        return Err("the rectangle is empty".into());
    }
    Ok(Rect::new(x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts))
}

/// Selects what a command made (the map view shows it selected; the next command without
/// words works on it).
fn select(ws: &mut Workspace, s: impl IntoIterator<Item = Selection>) {
    let all: Vec<Selection> = s.into_iter().filter(|s| *s != Selection::None).collect();
    ws.sel = all.first().copied().unwrap_or_default();
    ws.picked = ws.doc.as_ref().map(|d| (d.map.name.clone(), all));
}

/// What a zone kind's word gives: the kind with the values a new one starts with.
pub fn zone_kind(ws: &Workspace, name: &str) -> Result<ZoneKind, String> {
    use crate::schema::Shape;
    let Some(Shape::Choice(variants)) = crate::schema::zone().at("/kind").map(|n| n.shape()) else { return Err("zones have no kinds".into()) };
    let v = variants.iter().find(|v| v.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("\"{name}\" is not a kind of zone ({})", variants.iter().map(|v| v.name).collect::<Vec<_>>().join(", ")))?;
    let mut kind: ZoneKind = serde_json::from_value(v.blank()).map_err(|e| e.to_string())?;
    // (What a blank one can't know: someone to spawn, and more than none of them.)
    if let ZoneKind::Spawner { character, count, .. } = &mut kind {
        *character = ws.project.db.characters.first().map(|c| c.id.clone()).unwrap_or_default();
        *count = (*count).max(1);
    }
    Ok(kind)
}

/// A value typed after a pointer: JSON (`3`, `true`, `"text"`, `{…}`), else the words as text.
fn typed(words: &[String]) -> serde_json::Value {
    let text = words.join(" ");
    serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text))
}

/// `value` with the place at `pointer` set to `new` (a missing last key of an object is added).
fn set_at(mut value: serde_json::Value, pointer: &str, new: serde_json::Value) -> Result<serde_json::Value, String> {
    if !pointer.starts_with('/') {
        return Err(format!("{pointer}: a place starts with / (/name, /facing, /triggers/0)"));
    }
    if let Some(v) = value.pointer_mut(pointer) {
        *v = new;
        return Ok(value);
    }
    let (parent, key) = pointer.rsplit_once('/').unwrap_or(("", pointer));
    match value.pointer_mut(parent) {
        Some(serde_json::Value::Object(m)) => {
            m.insert(key.replace("~1", "/").replace("~0", "~"), new);
            Ok(value)
        }
        _ => Err(format!("there is no {pointer}")),
    }
}

// ------------------------------------------------------------------ the commands' bodies

pub(crate) fn place(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let kind = crate::commands::kind_named(word(a, 0, "kind")?)?;
    let id = word(a, 1, "id")?.to_string();
    let (world, snap, t) = feet_point(ws, a, 2)?;
    match kind {
        RefKind::Structure => {
            let made = ws.place_structure(&id, t)?;
            select(ws, made.iter().map(|u| Selection::Entity(*u)));
            Ok(ws.status.0.clone())
        }
        RefKind::Prop if !ws.prop_acts(&id) => {
            let d = ws.place_scenery(&id, ws.scenery_spot_with(&id, world, snap), None, false, 0)?;
            select(ws, Some(Selection::Scenery(d)));
            Ok(format!("Placed {} on {}, {} as scenery", ws.def_label(rustpg_engine::entity::EntityKind::Prop, &id), t.0, t.1))
        }
        _ => {
            let ek = entity_kind(kind).ok_or_else(|| format!("a {} isn't placed on a map (scatter: map.scatter)", kind.name()))?;
            // (Whole tiles: on the tile grid, as placing has always put things.)
            let snap = if snap == Snap::Own { Snap::Tiles } else { snap };
            let uid = ws.place_entity_at(ek, &id, world, snap, 0)?;
            select(ws, Some(Selection::Entity(uid)));
            Ok(format!("{} (e{uid})", ws.status.0))
        }
    }
}

pub(crate) fn scenery(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let prop = word(a, 0, "prop")?.to_string();
    let (at, snap, t) = feet_point(ws, a, 1)?;
    let d = ws.place_scenery(&prop, ws.scenery_spot_with(&prop, at, snap), layer(a.get(3))?, false, 0)?;
    select(ws, Some(Selection::Scenery(d)));
    Ok(format!("Placed {prop} on {}, {} as scenery", t.0, t.1))
}

pub(crate) fn row(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let prop = word(a, 0, "prop")?.to_string();
    let (from, to) = (point(ws, a, 1)?, point(ws, a, 3)?);
    let n = ws.place_row(&prop, from, to, layer(a.get(5))?)?;
    Ok(format!("Placed a row of {n}"))
}

/// `map.along prop ID X1 Y1 X2 Y2 [X3 Y3…] [STEP] [turn DEG] [scenery|thing] [flat|sorted|above]` (0.43): the
/// points as [`place`] reads a place (tiles, a whole number the tile's middle; fractions; `NNpx`), an odd number left
/// over the spacing (tiles or `NNpx`).
pub(crate) fn along(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let kind = crate::commands::kind_named(word(a, 0, "kind")?)?;
    if kind != RefKind::Prop {
        return Err(format!("only props are placed along a line, not a {} (map.place puts one down)", kind.name()));
    }
    let id = word(a, 1, "prop")?.to_string();
    let (mut numbers, mut turn, mut scenery, mut lay) = (Vec::new(), 0, None, None);
    let mut k = 2;
    while k < a.len() {
        match a[k].as_str() {
            "turn" => {
                turn = num::<f32>(a, k + 1, "degrees to turn")?.round() as i32;
                k += 1;
            }
            "scenery" => scenery = Some(true),
            "thing" | "things" => scenery = Some(false),
            "flat" | "sorted" | "standing" | "above" => lay = layer(Some(&a[k]))?,
            _ => numbers.push(k),
        }
        k += 1;
    }
    let mut points = Vec::new();
    for [x, y] in numbers.as_chunks::<2>().0 {
        points.push(feet_point(ws, &[a[*x].clone(), a[*y].clone()], 0)?.0);
    }
    if points.len() < 2 {
        return Err("a line needs two points at least: X1 Y1 X2 Y2".into());
    }
    let step = match numbers.len() % 2 {
        1 => Some(tiles_or_px(ws, a, numbers[numbers.len() - 1], "spacing")? * ws.ts()),
        _ => None,
    };
    let (placed, said) = ws.place_along(&id, &points, step, turn, scenery, lay)?;
    select(ws, placed);
    Ok(said)
}

pub(crate) fn scatter(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let set = word(a, 0, "scatter set")?.to_string();
    let Some(name) = ws.project.db.scatter_set(&set).map(|s| if s.name.is_empty() { s.id.clone() } else { s.name.clone() }) else { return Err(format!("there is no scatter set \"{set}\"")) };
    let at = point(ws, a, 1)?;
    let radius: f32 = num(a, 3, "radius in tiles")?;
    let seed: u64 = a.get(4).map_or(Ok(1), |_| num(a, 4, "seed"))?;
    let snap = ws.snap_map().ok_or("no map is open")?;
    let n = ws.scatter(&set, at, radius * ws.ts(), seed);
    ws.commit_map(*snap, &format!("Scatter {name}"));
    Ok(format!("Scattered {}", crate::words::count_of(n, "prop")))
}

pub(crate) fn paint(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let value = material(ws, word(a, 0, "material")?)?;
    let at = point(ws, a, 1)?;
    let size: f32 = a.get(3).filter(|w| *w != "square").map_or(Ok(1.0), |_| num(a, 3, "brush size in tiles"))?;
    let brush = Brush { size: size * ws.ts(), square: a.iter().skip(3).any(|w| w == "square"), snap: true };
    let cells = ws.ground_dab(brush, at, value);
    said_painted(ws, cells, value)
}

pub(crate) fn paint_line(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let value = material(ws, word(a, 0, "material")?)?;
    let (from, to) = (point(ws, a, 1)?, point(ws, a, 3)?);
    let width: f32 = a.get(5).map_or(Ok(1.0), |_| num(a, 5, "width in tiles"))?;
    let brush = Brush { size: width * ws.ts() / 2.0, square: false, snap: false };
    let cells = ws.ground_line(brush, from, to, value);
    said_painted(ws, cells, value)
}

pub(crate) fn paint_rect(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let value = material(ws, word(a, 0, "material")?)?;
    let r = rect(ws, a, 1)?;
    let brush = Brush { size: ws.ts(), square: false, snap: true };
    let cells = ws.ground_rect(brush, r.point(), r.point() + r.size(), value);
    said_painted(ws, cells, value)
}

/// The ring's width after the word `ring` from word `k` on (`ring 1.5`, in tiles; `ring` alone: one
/// tile), or none for a filled shape.
fn ring(ws: &Workspace, a: &[String], k: usize) -> Result<Option<f32>, String> {
    match a.get(k).map(String::as_str) {
        None | Some("") => Ok(None),
        Some("ring") => Ok(Some(a.get(k + 1).map_or(Ok(1.0), |_| num::<f32>(a, k + 1, "ring width in tiles"))? * ws.ts())),
        Some(o) => Err(format!("{o}: ring WIDTH, or nothing for a filled one")),
    }
}

/// A circle or an ellipse of ground: its middle (tiles, the middle of a tile for whole numbers),
/// half axes in tiles, filled or a ring.
fn ellipse(ws: &mut Workspace, a: &[String], circle: bool) -> Out {
    map_name(ws)?;
    ws.unname();
    let value = material(ws, word(a, 0, "material")?)?;
    let at = point(ws, a, 1)?;
    let ts = ws.ts();
    let (rx, ry): (f32, f32) = if circle {
        let r = num(a, 3, "radius in tiles")?;
        (r, r)
    } else {
        (num(a, 3, "half width in tiles")?, num(a, 4, "half height in tiles")?)
    };
    if rx <= 0.0 || ry <= 0.0 {
        return Err("a radius is more than 0 tiles".into());
    }
    let ring = ring(ws, a, if circle { 4 } else { 5 })?;
    let doc = ws.doc.as_mut().ok_or("no map is open")?;
    let cells = doc.map.ground.paint_ellipse((at.x, at.y), rx * ts, ry * ts, ring, value);
    said_painted(ws, cells, value)
}

pub(crate) fn circle(ws: &mut Workspace, a: &[String]) -> Out {
    ellipse(ws, a, true)
}

pub(crate) fn paint_ellipse(ws: &mut Workspace, a: &[String]) -> Out {
    ellipse(ws, a, false)
}

pub(crate) fn smooth(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let at = point(ws, a, 0)?;
    let r: f32 = a.get(2).map_or(Ok(1.0), |_| num(a, 2, "radius in tiles"))?;
    let brush = Brush { size: r * ws.ts(), square: false, snap: false };
    let changes = ws.ground_smooth(brush, at, at);
    match ws.ground_commit_changes(changes, "Smooth the ground") {
        0 => Ok("Nothing changed: the edges there are round already".into()),
        n => Ok(format!("Rounded {}", crate::words::count_of(n, "cell"))),
    }
}

pub(crate) fn fill(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let value = material(ws, word(a, 0, "material")?)?;
    let at = point(ws, a, 1)?;
    let cells = ws.ground_fill(at, value);
    said_painted(ws, cells, value)
}

pub(crate) fn water_way(ws: &mut Workspace, a: &[String]) -> Out {
    use rustpg_engine::map::WaterFlow;
    map_name(ws)?;
    ws.unname();
    let at = point(ws, a, 0)?;
    const WORDS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let way = match word(a, 2, "way (degrees, a compass word, still or auto)")? {
        "auto" => None,
        "still" => Some(WaterFlow::Still),
        w => match (WORDS.iter().position(|c| *c == w), w.parse::<f32>()) {
            (Some(k), _) => Some(WaterFlow::Toward(k as f32 * 45.0)),
            (None, Ok(d)) if d.is_finite() => Some(WaterFlow::Toward(d)),
            _ => return Err(format!("{w} is no way: degrees (0 north, 90 east, 180 south, 270 west), a compass word (south-east), still or auto")),
        },
    };
    ws.set_water_way(at, way)
}

pub(crate) fn collision(ws: &mut Workspace, a: &[String]) -> Out {
    use rustpg_engine::map::CollisionOverride;
    map_name(ws)?;
    let value = match word(a, 0, "solid, walkable or auto")? {
        "solid" => CollisionOverride::Solid,
        "walkable" | "open" => CollisionOverride::Walkable,
        "auto" => CollisionOverride::Auto,
        o => return Err(format!("{o}: solid, walkable or auto")),
    } as u8;
    let (x, y) = tile(a, 1)?;
    let (w, h): (i32, i32) = if a.len() > 3 { (num(a, 3, "width")?, num(a, 4, "height")?) } else { (1, 1) };
    let doc = ws.doc.as_mut().ok_or("no map is open")?;
    if !doc.map.in_bounds(x, y) || w < 1 || h < 1 {
        return Err("that is outside the map".into());
    }
    let undo = doc.undo_depth();
    doc.begin_stroke();
    for ty in y..y + h {
        for tx in x..x + w {
            doc.paint_collision(tx, ty, value);
        }
    }
    doc.end_stroke();
    if doc.undo_depth() == undo {
        return Ok("Nothing changed: the tiles are so already".into());
    }
    ws.unname();
    ws.begin("Paint collision");
    ws.stale = true;
    Ok(format!("Painted collision on {} x {} tiles", w, h))
}

pub(crate) fn zone(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    ws.unname();
    let kind = zone_kind(ws, word(a, 0, "kind of zone")?)?;
    let (x, y) = tile(a, 1)?;
    let (w, h): (i32, i32) = (num(a, 3, "width")?, num(a, 4, "height")?);
    let shape = match a.get(5).map(String::as_str) {
        None | Some("" | "rect" | "rectangle") => rustpg_engine::map::ZoneShape::Rectangle,
        Some("round") => rustpg_engine::map::ZoneShape::Round,
        Some(o) => return Err(format!("{o}: round (the circle or ellipse in the rectangle), or nothing")),
    };
    let uid = ws.add_zone_shaped(kind, (x, y, w, h), shape)?;
    select(ws, Some(Selection::Zone(uid)));
    Ok(format!("Added zone {} (z{uid})", ws.describe_object(Selection::Zone(uid))))
}

pub(crate) fn delete(ws: &mut Workspace, a: &[String]) -> Out {
    let what = things(ws, a, 0)?;
    ws.unname();
    let n = ws.delete_objects(&what);
    select(ws, None);
    Ok(format!("Deleted {}", crate::words::count_of(n, "thing")))
}

pub(crate) fn duplicate(ws: &mut Workspace, a: &[String]) -> Out {
    let what = things(ws, a, 0)?;
    ws.unname();
    let made = ws.duplicate_objects(&what);
    select(ws, made.iter().copied());
    Ok(format!("Made {}", crate::words::count_of(made.len(), "copy")))
}

pub(crate) fn move_by(ws: &mut Workspace, a: &[String]) -> Out {
    let (dx, dy) = (tiles_or_px(ws, a, 0, "tiles east")?, tiles_or_px(ws, a, 1, "tiles south")?);
    let what = things(ws, a, 2)?;
    ws.unname();
    let now = ws.move_objects(&what, dx, dy);
    select(ws, now.iter().copied());
    Ok(format!("Moved {} by {dx}, {dy}", crate::words::count_of(now.len(), "thing")))
}

pub(crate) fn turn(ws: &mut Workspace, a: &[String]) -> Out {
    // (A number first: degrees, 0.42; none: a quarter further.)
    let by = a.first().and_then(|w| w.parse::<i32>().ok());
    let what = things(ws, a, by.map_or(0, |_| 1))?;
    ws.unname();
    let mut last = None;
    for s in what {
        last = Some(match (s, by) {
            (Selection::Entity(_) | Selection::Scenery(_), Some(deg)) => ws.turn_by(s, deg)?,
            (Selection::Entity(uid), None) => {
                ws.turn_entity(uid)?;
                s
            }
            (Selection::Scenery(d), None) => Selection::Scenery(ws.turn_scenery(d)?),
            _ => return Err("only placed things and scenery turn".into()),
        });
    }
    select(ws, last);
    Ok(match last.and_then(|s| ws.degrees_of(s)) {
        Some(d) if by.is_some() => format!("Turned to {d} degrees"),
        _ => "Turned".into(),
    })
}

/// `map.angle DEGREES THING…`: turned to that angle in all (0.42).
pub(crate) fn angle(ws: &mut Workspace, a: &[String]) -> Out {
    let deg: i32 = num(a, 0, "degrees")?;
    let what = things(ws, a, 1)?;
    ws.unname();
    let mut last = None;
    for s in what {
        last = Some(ws.set_degrees(s, deg)?);
    }
    select(ws, last);
    Ok(format!("Turned to {} degrees", last.and_then(|s| ws.degrees_of(s)).unwrap_or(deg.rem_euclid(360))))
}

/// `map.put X Y [THING]`: its feet put there (0.42), as [`place`] reads a place.
pub(crate) fn put(ws: &mut Workspace, a: &[String]) -> Out {
    let (at, snap, _) = feet_point(ws, a, 0)?;
    let [s] = things(ws, a, 2)?[..] else { return Err("name one thing (e12, a name, X,Y, PROP@X,Y)".into()) };
    let feet = match s {
        Selection::Entity(uid) => {
            let e = ws.doc.as_ref().and_then(|d| d.map.entity(uid)).ok_or("it is gone from the map")?;
            let (kind, def) = (e.kind, e.def.clone());
            ws.snap_feet(kind, &def, at, if snap == Snap::Own { Snap::Tiles } else { snap })
        }
        Selection::Scenery(d) => {
            let prop = ws.doc.as_ref().and_then(|doc| doc.map.decor_defs.get(d.def as usize).cloned()).unwrap_or_default();
            ws.scenery_spot_with(&prop, at, snap)
        }
        _ => return Err("only placed things and scenery are put by their feet (zones: map.move)".into()),
    };
    ws.unname();
    let now = ws.move_to(s, feet)?;
    select(ws, Some(now));
    Ok(format!("Put at {}, {} (pixels)", feet.x, feet.y))
}

pub(crate) fn align(ws: &mut Workspace, a: &[String]) -> Out {
    let row = match word(a, 0, "row or column")? {
        "row" => true,
        "column" => false,
        o => return Err(format!("{o}: row or column")),
    };
    let what = things(ws, a, 1)?;
    if what.len() < 2 {
        return Err("name two things or more (the first stays where it is)".into());
    }
    ws.unname();
    let now = ws.align_objects(&what, row);
    select(ws, now.iter().copied());
    Ok(format!("Put {} in a {}", crate::words::count_of(now.len(), "thing"), if row { "row" } else { "column" }))
}

pub(crate) fn replace(ws: &mut Workspace, a: &[String]) -> Out {
    let kind = crate::commands::kind_named(word(a, 0, "kind")?)?;
    let id = word(a, 1, "id")?.to_string();
    let what = things(ws, a, 2)?;
    ws.unname();
    let now = ws.replace_objects(&what, kind, &id)?;
    select(ws, now.iter().copied());
    Ok(format!("Replaced with {id}"))
}

pub(crate) fn interactive(ws: &mut Workspace, a: &[String]) -> Out {
    let [Selection::Scenery(d)] = things(ws, a, 0)?[..] else { return Err("that is no scenery (PROP@X,Y)".into()) };
    ws.unname();
    let uid = ws.make_interactive(d)?;
    select(ws, Some(Selection::Entity(uid)));
    Ok(format!("{} is interactive (e{uid})", ws.describe_object(Selection::Entity(uid))))
}

pub(crate) fn make_scenery(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    ws.unname();
    let d = ws.make_scenery(uid)?;
    select(ws, Some(Selection::Scenery(d)));
    Ok("It is scenery now".into())
}

pub(crate) fn copy(ws: &mut Workspace, a: &[String]) -> Out {
    let what = things(ws, a, 0)?;
    let clip = ws.copy_objects(&what).ok_or("nothing of that is on the map")?;
    let n = clip.len();
    ws.clip = Some(clip);
    Ok(format!("Copied {}", crate::words::count_of(n, "thing")))
}

pub(crate) fn cut(ws: &mut Workspace, a: &[String]) -> Out {
    let what = things(ws, a, 0)?;
    let clip = ws.copy_objects(&what).ok_or("nothing of that is on the map")?;
    ws.unname();
    let n = ws.delete_objects(&what);
    ws.clip = Some(clip);
    select(ws, None);
    Ok(format!("Cut {}", crate::words::count_of(n, "thing")))
}

pub(crate) fn paste(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let t = tile(a, 0)?;
    let clip = ws.clip.clone().ok_or("nothing is copied (map.copy)")?;
    ws.unname();
    let made = ws.paste_objects(&clip, t);
    if made.is_empty() {
        return Err("nothing of it lands on the map there".into());
    }
    select(ws, made.iter().copied());
    Ok(format!("Pasted {} at {}, {}", crate::words::count_of(made.len(), "thing"), t.0, t.1))
}

pub(crate) fn waypoint(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    let t = tile(a, 1)?;
    ws.unname();
    let n = ws.add_waypoint(uid, t)?;
    Ok(format!("{} walks a route of {}", ws.describe_object(Selection::Entity(uid)), crate::words::count_of(n, "waypoint")))
}

pub(crate) fn waypoint_remove(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    ws.unname();
    if !ws.remove_waypoint(uid) {
        return Err("it has no waypoint".into());
    }
    Ok("Took its last waypoint away".into())
}

pub(crate) fn stop(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    let t = tile(a, 1)?;
    let at = match a.get(3) {
        Some(_) => Some(one_entity(ws, a, 3)?),
        None => None,
    };
    ws.unname();
    ws.add_stop(uid, t, at)
}

pub(crate) fn stop_remove(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    ws.unname();
    if !ws.remove_stop(uid) {
        return Err("it has no stop".into());
    }
    Ok("Took its last stop away".into())
}

pub(crate) fn spot(ws: &mut Workspace, a: &[String]) -> Out {
    let uid = one_entity(ws, a, 0)?;
    let k: usize = num(a, 2, "number (1 = the first)")?;
    let spot = match word(a, 1, "waypoint or stop")? {
        "waypoint" => Spot::Waypoint(k.saturating_sub(1)),
        "stop" => Spot::Stop(k.saturating_sub(1)),
        o => return Err(format!("{o}: waypoint or stop")),
    };
    let t = tile(a, 3)?;
    if !ws.spots_of(uid).iter().any(|(s, _)| *s == spot) {
        return Err(format!("it has no {} {k} on this map", a[1]));
    }
    ws.unname();
    let label = ws.spot_label(uid, spot);
    let snap = ws.snap_map().ok_or("no map is open")?;
    ws.set_spot(uid, spot, t);
    if !ws.commit_map(*snap, &label) {
        return Ok("Nothing changed: it is there already".into());
    }
    Ok(label)
}

pub(crate) fn set(ws: &mut Workspace, a: &[String]) -> Out {
    let what = thing(ws, word(a, 0, "thing (e12, z3, a name)")?)?;
    let pointer = word(a, 1, "place (/name, /facing…)")?;
    let new = typed(&a[2.min(a.len())..]);
    ws.unname();
    let label = ws.object_step_name(what, Some(pointer.trim_start_matches('/')));
    ws.begin(&label);
    match what {
        Selection::Entity(uid) => ws.set_entity_value(uid, set_at(ws.entity_value(uid).ok_or("it is gone from the map")?, pointer, new)?)?,
        Selection::Zone(uid) => ws.set_zone_value(uid, set_at(ws.zone_value(uid).ok_or("it is gone from the map")?, pointer, new)?)?,
        _ => return Err("only placed things and zones have fields (scenery: map.interactive first)".into()),
    }
    select(ws, Some(what));
    Ok(label)
}

pub(crate) fn settings(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let pointer = word(a, 0, "place (/music, /lighting…)")?;
    let new = typed(&a[1.min(a.len())..]);
    ws.unname();
    let label = ws.object_step_name(Selection::None, Some(pointer.trim_start_matches('/')));
    ws.begin(&label);
    ws.set_map_settings_value(set_at(ws.map_settings_value().ok_or("no map is open")?, pointer, new)?)?;
    Ok(label)
}

pub(crate) fn link(ws: &mut Workspace, a: &[String]) -> Out {
    let (ma, za, mb, zb) = (word(a, 0, "map")?, word(a, 1, "zone")?, word(a, 2, "other map")?, word(a, 3, "zone there")?);
    for m in [ma, mb] {
        if !ws.maps.iter().any(|x| x == m) {
            return Err(format!("\"{m}\" is not a map"));
        }
    }
    ws.unname();
    ws.link_transitions((ma, za), (mb, zb))?;
    Ok(format!("{ma}'s {za} and {mb}'s {zb} lead to each other"))
}

pub(crate) fn save_structure(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let (x, y): (u32, u32) = (num(a, 0, "x")?, num(a, 1, "y")?);
    let (w, h): (u32, u32) = (num(a, 2, "width")?, num(a, 3, "height")?);
    let rest = &a[4.min(a.len())..];
    let ground = !rest.iter().any(|w| w == "noground");
    let name = rest.iter().filter(|w| *w != "noground").cloned().collect::<Vec<_>>().join(" ");
    ws.unname();
    let id = ws.save_as_structure((x, y, w, h), &name, ground)?;
    Ok(format!("Saved as the structure {id}"))
}

/// `-` for none.
fn or_none(w: &str) -> &str {
    if w == "-" {
        ""
    } else {
        w
    }
}

fn roof_kind(w: Option<&String>) -> Result<rustpg_engine::defs::RoofKind, String> {
    use rustpg_engine::defs::RoofKind;
    match w.map(String::as_str) {
        None | Some("gable") => Ok(RoofKind::Gable),
        Some("hip") => Ok(RoofKind::Hip),
        Some("shed") => Ok(RoofKind::Shed),
        Some("flat") => Ok(RoofKind::Flat),
        Some("cone") => Ok(RoofKind::Cone),
        Some("dome") => Ok(RoofKind::Dome),
        Some(o) => Err(format!("{o}: gable, hip, shed, flat, cone or dome")),
    }
}

/// The words `NAME VALUE` (`door room_door`) taken out of `a`: the value, and the rest.
fn named(a: &[String], name: &str) -> (Option<String>, Vec<String>) {
    match a.iter().position(|w| w == name) {
        Some(k) => (a.get(k + 1).cloned(), a.iter().enumerate().filter(|(i, _)| *i != k && *i != k + 1).map(|(_, w)| w.clone()).collect()),
        None => (None, a.to_vec()),
    }
}

pub(crate) fn walls(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let (door, a) = named(a, "door");
    let wall = word(&a, 0, "wall")?.to_string();
    let points: Vec<(i32, i32)> = (1..a.len()).step_by(2).map(|k| tile(&a, k)).collect::<Result<_, _>>()?;
    if points.is_empty() {
        return Err("where? wall points X Y X Y…".into());
    }
    ws.unname();
    let n = ws.build_walls_with_door(&wall, &points, door.as_deref().unwrap_or(""))?;
    Ok(format!("Built {}{}", crate::words::count_of(n, "wall piece"), if door.is_some() { " with a door in the middle" } else { "" }))
}

pub(crate) fn room(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let (door, a) = named(a, "door");
    let (window, a) = named(&a, "window");
    let a = &a[..];
    let r = rect(ws, a, 0)?;
    let (wall, floor) = (word(a, 4, "wall (- for none)")?.to_string(), word(a, 5, "floor (- for none)")?.to_string());
    let rest = &a[6.min(a.len())..];
    let all = rest.iter().any(|w| w == "all");
    let roof = rest.iter().position(|w| w == "roof").map(|k| rest.get(k + 1).map_or("", |s| or_none(s)).to_string());
    if rest.iter().any(|w| w == "round") {
        if roof.is_some() {
            return Err("a round room has no roof: build a round house instead (map.house … round)".into());
        }
        ws.unname();
        return ws.build_round_room(r, or_none(&wall), or_none(&floor));
    }
    if (door.is_some() || window.is_some()) && !all {
        return Err("a door and windows go into a room with walls on all four sides: add the word all".into());
    }
    ws.unname();
    ws.build_room_with(r, or_none(&wall), or_none(&floor), all, roof.as_deref().map(|s| (s, rustpg_engine::defs::RoofKind::Gable)), door.as_deref().unwrap_or(""), window.as_deref().unwrap_or(""))
}

pub(crate) fn level(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let (window, a) = named(a, "window");
    let (wall, a) = named(&a, "wall");
    let (floor, a) = named(&a, "floor");
    let at: (i32, i32) = tile(&a, 0)?;
    let up = match word(&a, 2, "up or down")? {
        "up" => true,
        "down" => false,
        o => return Err(format!("{o}: up or down")),
    };
    let name = a.get(3).cloned().unwrap_or_default();
    ws.unname();
    ws.add_level_with(at, up, &name, window.as_deref().unwrap_or(""), wall.as_deref().unwrap_or(""), floor.as_deref().unwrap_or(""))
}

pub(crate) fn house(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let r = rect(ws, a, 0)?;
    let look = a.get(4).map_or("", |s| or_none(s)).to_string();
    // (Then the storeys, and round with its roof's kind, in any order.)
    let rest = &a[5.min(a.len())..];
    let storeys: u8 = match rest.iter().find(|w| w.chars().all(|c| c.is_ascii_digit())) {
        Some(n) => n.parse().map_err(|_| format!("{n}: storeys, 1 to 3"))?,
        None => 1,
    };
    if let Some(w) = rest.iter().find(|w| !w.chars().all(|c| c.is_ascii_digit()) && !["round", "cone", "dome", "flat"].contains(&w.as_str())) {
        return Err(format!("{w}: storeys, round, cone, dome or flat"));
    }
    let round = rest.iter().any(|w| w == "round");
    let roof = roof_kind(rest.iter().find(|w| ["cone", "dome", "flat"].contains(&w.as_str())).or(Some(&"cone".to_string())))?;
    ws.unname();
    if round {
        ws.build_round_house(r, &look, storeys, roof)
    } else if rest.iter().any(|w| w == "cone" || w == "dome") {
        Err("a cone or a dome is a round house's roof: add the word round".into())
    } else {
        ws.build_house(r, &look, storeys)
    }
}

pub(crate) fn roof(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let (x, y): (i32, i32) = tile(a, 0)?;
    let (w, h): (i32, i32) = (num(a, 2, "width")?, num(a, 3, "height")?);
    let look = a.get(4).map_or("", |s| or_none(s)).to_string();
    let kind = roof_kind(a.get(5))?;
    let cells: std::collections::BTreeSet<(i32, i32)> = (y..y + h).flat_map(|ty| (x..x + w).map(move |tx| (tx, ty))).collect();
    if cells.is_empty() {
        return Err("the rectangle is empty".into());
    }
    ws.unname();
    ws.build_roof(&cells, &look, kind, "")
}

pub(crate) fn opening(ws: &mut Workspace, a: &[String]) -> Out {
    use crate::build::Put;
    map_name(ws)?;
    let at = point(ws, a, 0)?;
    let what = match word(a, 2, "door, window or gap")? {
        "door" => Put::Door,
        "window" => Put::Window,
        "gap" => Put::Gap,
        o => return Err(format!("{o}: door, window or gap")),
    };
    let piece = a.get(3).cloned().unwrap_or_default();
    ws.unname();
    ws.put_opening(at, what, &piece)
}

pub(crate) fn take_opening(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let at = point(ws, a, 0)?;
    let wall = a.get(2).cloned().unwrap_or_default();
    ws.unname();
    ws.take_opening(at, &wall)
}

pub(crate) fn take_wall(ws: &mut Workspace, a: &[String]) -> Out {
    map_name(ws)?;
    let at = point(ws, a, 0)?;
    ws.unname();
    ws.take_wall(at)
}

/// Hide / show (`lock`: lock / unlock) in the Outliner.
pub(crate) fn mark(ws: &mut Workspace, a: &[String], lock: bool, on: bool) -> Out {
    let what = things(ws, a, 0)?;
    let map = map_name(ws)?;
    let n = ws.set_view_marks(&map, &what, lock, on);
    let word = match (lock, on) {
        (false, true) => "hidden",
        (false, false) => "shown",
        (true, true) => "locked",
        (true, false) => "unlocked",
    };
    Ok(format!("{} {word}", crate::words::count_of(n, "thing")))
}

pub(crate) fn structure_open(ws: &mut Workspace, a: &[String]) -> Out {
    let id = word(a, 0, "structure")?.to_string();
    let name = ws.open_structure(&id)?;
    ws.open_map(&name);
    Ok(format!("Opened the structure {id} as the map {name}"))
}

pub(crate) fn structure_resize(ws: &mut Workspace, a: &[String]) -> Out {
    let id = word(a, 0, "structure")?.to_string();
    let (w, h): (u32, u32) = (num(a, 1, "width")?, num(a, 2, "height")?);
    ws.unname();
    ws.resize_structure(&id, w, h)?;
    Ok(format!("The structure {id} is {w} x {h} tiles"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_set_in_data() {
        let v = serde_json::json!({"name": "a", "list": [1, 2], "o": {}});
        assert_eq!(set_at(v.clone(), "/name", "b".into()).unwrap()["name"], "b");
        assert_eq!(set_at(v.clone(), "/list/1", 5.into()).unwrap()["list"][1], 5);
        assert_eq!(set_at(v.clone(), "/o/new", true.into()).unwrap()["o"]["new"], true);
        assert!(set_at(v.clone(), "/nope/x", 1.into()).is_err() && set_at(v, "name", 1.into()).is_err());
        assert_eq!(typed(&["3".into()]), serde_json::json!(3));
        assert_eq!(typed(&["two".into(), "words".into()]), serde_json::json!("two words"));
    }
}
