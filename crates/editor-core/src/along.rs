//! Placing along a line (0.43): a row of one prop from point to point (cliff pieces, fences,
//! hedges), each piece turned so its long side follows the line. The map view's *Along a line*
//! (the Place tool), the command `map.along` and the agents' `place_objects {along}`.

use gfx::math::{vec2, Vec2};
use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::PropDef;
use rustpg_engine::entity::{EntityInstance, EntityKind};

use crate::workspace::{Selection, Workspace};

/// The most pieces one line places: more is refused (a line across a whole map of fence posts
/// is a mistake more often than a wish).
pub const MOST: usize = 500;

/// One piece of a line: where its feet go (world pixels) and how far it is turned in all
/// (degrees, 0 = as the prop was made, facing south; 90 = west).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub feet: Vec2,
    pub degrees: i32,
}

/// How long a piece of `p` is along a line: the long side of its hitbox (at least a pixel).
pub fn piece_length(p: &PropDef) -> f32 {
    p.hitbox[0].max(p.hitbox[1]).max(1.0)
}

/// Whether prop `p` keeps quarter turns (a 3D model with *Snap to*, a block, a door, a seat…: fences, hedges, rock
/// walls): along a line it is held to rows and columns ([`held`]), a slanted line would make a staircase of it.
pub fn keeps_quarters(p: &PropDef) -> bool {
    p.turns() && !p.turns_freely()
}

/// The points of a line for prop `p` as they are placed: for one that keeps quarter turns ([`keeps_quarters`]) each
/// part held to a row or a column, the way it runs most (east or west: the next point keeps its x and takes the
/// previous one's y; else its y and the previous x), from the first point on; for others as they are. The second value
/// says whether a point moved.
pub fn held(p: &PropDef, points: &[Vec2]) -> (Vec<Vec2>, bool) {
    if !keeps_quarters(p) || points.is_empty() {
        return (points.to_vec(), false);
    }
    let mut out = vec![points[0]];
    for &b in &points[1..] {
        let a = *out.last().unwrap();
        let d = b - a;
        out.push(if d.x.abs() >= d.y.abs() { vec2(b.x, a.y) } else { vec2(a.x, b.y) });
    }
    let moved = out.iter().zip(points).any(|(a, b)| a.distance(*b) > 0.01);
    (out, moved)
}

/// The pieces of `p` from point to point of `points` (world pixels), `step` apart at most
/// (`None`: [`piece_length`]), each turned so its long side follows its part of the line and
/// `turn` degrees more. Each part of the line holds a whole number of pieces spread evenly from
/// its first point to its last (so a corner has no gap along the line: pieces come a little
/// closer than `step` when the part isn't a whole number of steps long); a piece's middle (what it
/// is drawn and turned round: [`rustpg_engine::decks::prop_middle`]) is on the line. What keeps to quarter turns (a fence on its grid) is
/// held to rows and columns first ([`held`]) and turned by quarters. Err when the line is too short, or more than [`MOST`] pieces.
pub fn pieces(p: &PropDef, points: &[Vec2], step: Option<f32>, turn: i32) -> Result<Vec<Piece>, String> {
    let points = &held(p, points).0;
    if points.len() < 2 {
        return Err("a line needs two points at least".into());
    }
    let step = step.unwrap_or_else(|| piece_length(p));
    if step.is_nan() || step < 1.0 {
        return Err("the spacing is at least a pixel".into());
    }
    let [w, h] = p.hitbox;
    // (At 0 degrees the hitbox's width runs west to east; turned by D its x axis runs along (cos D, sin D): the quarter
    // turns go from south towards west, y downward. A piece longer north to south is turned a quarter less.)
    let base = if h > w { -90.0 } else { 0.0 };
    let mut out = Vec::new();
    for part in points.windows(2) {
        let (a, b) = (part[0], part[1]);
        let len = a.distance(b);
        if len < 0.5 {
            continue;
        }
        let n = ((len / step - 0.05).ceil() as usize).max(1);
        if out.len() + n > MOST {
            return Err(format!("that is more than {MOST} pieces: a shorter line, or a longer spacing"));
        }
        let dir = (b - a) / len;
        let along = dir.y.atan2(dir.x).to_degrees();
        let mut degrees = (along + base).round() as i32 + turn;
        if keeps_quarters(p) {
            degrees = (degrees as f32 / 90.0).round() as i32 * 90;
        } else if !p.turns() {
            degrees = 0;
        }
        let degrees = degrees.rem_euclid(360);
        // (A prop is drawn and blocks round its middle, half its depth at its quarter turn north of its feet, whatever
        // its angle beyond the quarter: `Assets::draw_prop`, `decks::prop_middle`.)
        let facing = rustpg_engine::decor::turn_facing(if p.turns() { rustpg_engine::decor::split_degrees(degrees).0 } else { 0 });
        let to_feet = vec2(0.0, p.hitbox_facing(facing)[1] / 2.0);
        for k in 0..n {
            let middle = a + dir * ((k as f32 + 0.5) * len / n as f32);
            out.push(Piece { feet: middle + to_feet, degrees });
        }
    }
    if out.is_empty() {
        return Err("the line is too short: its points are the same".into());
    }
    Ok(out)
}

impl Workspace {
    /// [`pieces`] of prop `prop` on the open map (for the map view's preview too).
    pub fn along_pieces(&self, prop: &str, points: &[Vec2], step: Option<f32>, turn: i32) -> Result<Vec<Piece>, String> {
        let p = self.project.db.prop(prop).ok_or_else(|| format!("there is no prop \"{prop}\""))?;
        pieces(p, points, step, turn)
    }

    /// The points of a line of prop `prop` as they are placed ([`held`]: rows and columns for one that keeps quarter
    /// turns); as given for a prop the project lacks.
    pub fn along_held(&self, prop: &str, points: &[Vec2]) -> Vec<Vec2> {
        match self.project.db.prop(prop) {
            Some(p) => held(p, points).0,
            None => points.to_vec(),
        }
    }

    /// Places prop `prop` along the line through `points` (world pixels): [`pieces`] says where
    /// and how turned. `scenery`: as scenery (`Some(true)`), as things of the map with a number
    /// each (`Some(false)`), or as the Place tool does (`None`: scenery unless the prop does
    /// something by itself, [`Self::prop_acts`]); `layer` for scenery (`None`: by the prop). One
    /// step of the history. Pieces whose feet fall outside the map are left out. Returns what
    /// was placed (selected by the caller) and the sentence said.
    pub fn place_along(&mut self, prop: &str, points: &[Vec2], step: Option<f32>, turn: i32, scenery: Option<bool>, layer: Option<DecorLayer>) -> Result<(Vec<Selection>, String), String> {
        let Some(def) = self.project.db.prop(prop).cloned() else { return Err(format!("there is no prop \"{prop}\"")) };
        let list = pieces(&def, points, step, turn)?;
        let moved = held(&def, points).1;
        let as_scenery = scenery.unwrap_or(!self.prop_acts(prop));
        let label = self.def_label(EntityKind::Prop, prop);
        let ts = self.ts();
        let snap = self.snap_map().ok_or("no map is open")?;
        let doc = self.doc.as_mut().ok_or("no map is open")?;
        let layer = layer.unwrap_or(if def.flat { DecorLayer::Flat } else { DecorLayer::Sorted });
        let mut placed = Vec::new();
        let mut outside = 0;
        for piece in &list {
            let at = piece.feet.round();
            if !doc.map.in_bounds((at.x / ts).floor() as i32, ((at.y - 0.5) / ts).floor() as i32) {
                outside += 1;
                continue;
            }
            if as_scenery {
                let slot = doc.map.decor_slot(prop);
                let mut d = Decor { def: slot, x: at.x as i32, y: at.y as i32, flip: false, state: 0, layer, angle: 0 };
                if def.turns() {
                    d.set_degrees(piece.degrees);
                }
                doc.map.decor.push(d);
                placed.push(Selection::Scenery(d));
            } else {
                let uid = doc.map.alloc_uid();
                let mut e = EntityInstance::new(uid, EntityKind::Prop, prop, at.x, at.y);
                if def.turns() {
                    e.set_degrees(piece.degrees);
                }
                doc.map.entities.push(e);
                placed.push(Selection::Entity(uid));
            }
        }
        if placed.is_empty() {
            return Err("the whole line is outside the map".into());
        }
        let n = placed.len();
        let what = format!("{n} {label}{}", if as_scenery { " as scenery" } else { "" });
        self.commit_map(*snap, &format!("Placed {what} along a line"));
        let mut said = format!("Placed {what} along a line");
        if outside > 0 {
            said += &format!(" ({outside} outside the map left out)");
        }
        if moved {
            said += &format!(" (held to rows and columns: {label} keeps quarter turns, a slanted line would make steps of it)");
        }
        if !def.turns() {
            said += &format!(" ({label} doesn't turn: no 3D model)");
        }
        self.set_status(said.clone());
        Ok((placed, said))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::PropDef;

    fn project(name: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-along-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // A cliff piece (a model, 64 long and 16 deep: turns freely), a railing made long
        // north to south (4 x 32), a fence on its grid (keeps the quarters) and a chest (a thing).
        let cliff = PropDef { name: "Cliff".into(), model: "cliff.glb".into(), hitbox: [64.0, 16.0], ..PropDef::fresh("cliff") };
        let rail = PropDef { name: "Rail".into(), model: "rail.glb".into(), hitbox: [4.0, 32.0], ..PropDef::fresh("rail") };
        let fence = PropDef { name: "Fence".into(), model: "fence.glb".into(), hitbox: [32.0, 4.0], snap: 32, ..PropDef::fresh("fence") };
        let chest = PropDef { name: "Chest".into(), model: "chest.glb".into(), hitbox: [28.0, 16.0], interactive: true, ..PropDef::fresh("chest") };
        ws.project.db.props.extend([cliff, rail, fence, chest]);
        ws.project.db.reindex();
        ws.open_map("start");
        ws.history_frame(None);
        (dir, ws)
    }

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 0.01
    }

    /// Where the pieces go and how they turn: evenly from point to point, the long side along
    /// the line, the middle on it; a corner turns the next part; quarter turns for a fence.
    #[test]
    fn pieces_follow_the_line() {
        let (dir, ws) = project("pieces");
        let db = &ws.project.db;
        let cliff = db.prop("cliff").unwrap();
        // East: 256 pixels of 64 each = 4 pieces, turned 0, feet 8 below the line (half the depth).
        let row = pieces(cliff, &[vec2(0.0, 100.0), vec2(256.0, 100.0)], None, 0).unwrap();
        assert_eq!(row.len(), 4);
        assert!(row.iter().all(|p| p.degrees == 0));
        assert!(close(row[0].feet, vec2(32.0, 108.0)) && close(row[3].feet, vec2(224.0, 108.0)), "{row:?}");
        // South: turned 90 (the quarter turns go from south to west: the long side runs north to south), the feet half
        // its turned depth (64) south of the middle.
        let row = pieces(cliff, &[vec2(100.0, 0.0), vec2(100.0, 128.0)], None, 0).unwrap();
        assert_eq!(row.iter().map(|p| p.degrees).collect::<Vec<_>>(), [90, 90]);
        assert!(close(row[0].feet, vec2(100.0, 64.0)), "{row:?}");
        // Slanted 45 degrees, 3 x 64 long: 3 pieces turned 45, their middles on the line.
        let len = 3.0 * 64.0;
        let b = vec2(len / 2f32.sqrt(), len / 2f32.sqrt());
        let row = pieces(cliff, &[Vec2::ZERO, b], None, 0).unwrap();
        assert_eq!(row.len(), 3);
        assert!(row.iter().all(|p| p.degrees == 45));
        let to_feet = vec2(0.0, 8.0);
        assert!(close(row[1].feet - to_feet, b / 2.0), "the middle piece's middle is the line's: {row:?}");
        // A spacing that doesn't fit: 200 pixels at 64 at most = 4 pieces 50 apart (no gap at the end).
        let row = pieces(cliff, &[vec2(0.0, 0.0), vec2(200.0, 0.0)], None, 0).unwrap();
        assert_eq!(row.len(), 4);
        assert!(close(row[1].feet - row[0].feet, vec2(50.0, 0.0)));
        // A given spacing and a turn more: 32 apart, turned 180.
        let row = pieces(cliff, &[vec2(0.0, 0.0), vec2(128.0, 0.0)], Some(32.0), 180).unwrap();
        assert_eq!((row.len(), row[0].degrees), (4, 180));
        // An L: east then south, each part its own pieces and turn.
        let row = pieces(cliff, &[vec2(0.0, 0.0), vec2(128.0, 0.0), vec2(128.0, 128.0)], None, 0).unwrap();
        assert_eq!(row.iter().map(|p| p.degrees).collect::<Vec<_>>(), [0, 0, 90, 90]);
        // The railing is long north to south: on a line east it is turned a quarter back (270), 32 apart.
        let rail = db.prop("rail").unwrap();
        let row = pieces(rail, &[vec2(0.0, 0.0), vec2(96.0, 0.0)], None, 0).unwrap();
        assert_eq!((row.len(), row[0].degrees), (3, 270));
        // A fence on its grid keeps the quarters: 30 degrees is 0, 60 is 90.
        let fence = db.prop("fence").unwrap();
        let at = |deg: f32| vec2(deg.to_radians().cos(), deg.to_radians().sin()) * 96.0;
        assert_eq!(pieces(fence, &[Vec2::ZERO, at(30.0)], None, 0).unwrap()[0].degrees, 0);
        assert_eq!(pieces(fence, &[Vec2::ZERO, at(60.0)], None, 0).unwrap()[0].degrees, 90);
        // Refusals: one point, the same point twice, too many pieces.
        assert!(pieces(cliff, &[Vec2::ZERO], None, 0).is_err());
        assert!(pieces(cliff, &[Vec2::ZERO, Vec2::ZERO], None, 0).unwrap_err().contains("too short"));
        assert!(pieces(cliff, &[Vec2::ZERO, vec2(100000.0, 0.0)], Some(10.0), 0).unwrap_err().contains("more than 500"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A prop that keeps quarter turns is held to rows and columns along a slanted line (no staircase of pieces): each
    /// part the way it runs most, from the first point on; one that turns freely keeps the slant.
    #[test]
    fn quarter_turns_are_held_to_rows_and_columns() {
        let (dir, ws) = project("held");
        let db = &ws.project.db;
        let (fence, cliff) = (db.prop("fence").unwrap(), db.prop("cliff").unwrap());
        assert!(keeps_quarters(fence) && !keeps_quarters(cliff));
        // Mostly east: the end keeps its x and takes the start's y; the pieces stand in one row.
        let (line, moved) = held(fence, &[vec2(16.0, 16.0), vec2(144.0, 60.0)]);
        assert!(moved);
        assert_eq!(line, [vec2(16.0, 16.0), vec2(144.0, 16.0)]);
        let row = pieces(fence, &[vec2(16.0, 16.0), vec2(144.0, 60.0)], None, 0).unwrap();
        assert_eq!(row.len(), 4);
        assert!(row.iter().all(|p| p.degrees == 0 && (p.feet.y - row[0].feet.y).abs() < 0.01), "one row: {row:?}");
        // Mostly south: a column at the start's x.
        assert_eq!(held(fence, &[vec2(16.0, 16.0), vec2(40.0, 200.0)]).0[1], vec2(16.0, 200.0));
        // A polyline: each corner held from the one before (an L stays an L, a slanted second part becomes a column).
        let (line, _) = held(fence, &[vec2(0.0, 0.0), vec2(128.0, 10.0), vec2(150.0, 128.0)]);
        assert_eq!(line, [vec2(0.0, 0.0), vec2(128.0, 0.0), vec2(128.0, 128.0)]);
        let row = pieces(fence, &[vec2(0.0, 0.0), vec2(128.0, 10.0), vec2(150.0, 128.0)], None, 0).unwrap();
        assert_eq!(row.iter().map(|p| p.degrees).collect::<Vec<_>>(), [0, 0, 0, 0, 90, 90, 90, 90]);
        // Along rows and columns already: nothing moves.
        assert!(!held(fence, &[vec2(0.0, 0.0), vec2(96.0, 0.0), vec2(96.0, 64.0)]).1);
        // The cliff turns freely: its line is kept as given, its pieces slanted.
        let (line, moved) = held(cliff, &[vec2(0.0, 0.0), vec2(128.0, 60.0)]);
        assert!(!moved && line[1] == vec2(128.0, 60.0));
        assert!(pieces(cliff, &[vec2(0.0, 0.0), vec2(128.0, 128.0)], None, 0).unwrap().iter().all(|p| p.degrees == 45));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Placed held, and the sentence says so (for the creator and for an agent): the command and the logic alike.
    #[test]
    fn a_slanted_fence_is_placed_in_a_row_and_said() {
        let (dir, mut ws) = project("held-place");
        let ts = ws.ts();
        let n = ws.doc.as_ref().unwrap().map.decor.len();
        let (placed, said) = ws.place_along("fence", &[vec2(2.0 * ts, 3.0 * ts), vec2(8.0 * ts, 5.0 * ts)], None, 0, Some(true), None).unwrap();
        ws.history_frame(None);
        assert_eq!(placed.len(), 6, "{said}");
        assert!(said.contains("held to rows and columns: Fence keeps quarter turns"), "{said}");
        let map = &ws.doc.as_ref().unwrap().map;
        assert!(map.decor[n..].iter().all(|d| d.y == map.decor[n].y && d.degrees() == 0), "one row: {:?}", &map.decor[n..]);
        // Already in a row: nothing said; the cliff slanted: nothing said either.
        let (_, said) = ws.place_along("fence", &[vec2(2.0 * ts, 8.0 * ts), vec2(5.0 * ts, 8.0 * ts)], None, 0, Some(true), None).unwrap();
        assert!(!said.contains("held"), "{said}");
        let (_, said) = ws.place_along("cliff", &[vec2(2.0 * ts, 10.0 * ts), vec2(8.0 * ts, 14.0 * ts)], None, 0, Some(true), None).unwrap();
        assert!(!said.contains("held"), "{said}");
        // The command says it too.
        let said = ws.run_line("map.along prop fence 2 16 8 18").unwrap();
        assert!(said.contains("held to rows and columns"), "{said}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Placed on the map as one step of the history, undone whole; scenery or things as the
    /// Place tool chooses, or as told; the command reads tiles and pixels.
    #[test]
    fn a_line_is_placed_as_one_step() {
        let (dir, mut ws) = project("place");
        let ts = ws.ts();
        let before = ws.doc.as_ref().unwrap().map.clone();
        let steps = ws.timeline.done.len();
        let (placed, said) = ws.place_along("cliff", &[vec2(2.0 * ts, 3.0 * ts), vec2(10.0 * ts, 3.0 * ts), vec2(10.0 * ts, 7.0 * ts)], None, 0, None, None).unwrap();
        ws.history_frame(None);
        assert_eq!(placed.len(), 4 + 2, "{said}");
        assert!(said.starts_with("Placed 6 Cliff as scenery along a line"), "{said}");
        assert_eq!(ws.timeline.done.len(), steps + 1);
        let map = &ws.doc.as_ref().unwrap().map;
        let mut degrees: Vec<i32> = map.decor.iter().map(|d| d.degrees()).collect();
        degrees.sort();
        assert_eq!(degrees, [0, 0, 0, 0, 90, 90]);
        ws.run("edit.undo", &[]).unwrap();
        let now = &ws.doc.as_ref().unwrap().map;
        assert_eq!((now.decor.len(), now.entities.len()), (before.decor.len(), before.entities.len()), "undone whole");
        // The chest does something: placed as things, each with a number, turned too.
        let (placed, _) = ws.place_along("chest", &[vec2(2.0 * ts, 9.0 * ts), vec2(2.0 * ts, 12.0 * ts)], Some(ts), 0, None, None).unwrap();
        ws.history_frame(None);
        assert_eq!(placed.len(), 3);
        let Selection::Entity(uid) = placed[0] else { panic!("a thing: {placed:?}") };
        assert_eq!(ws.doc.as_ref().unwrap().map.entity(uid).unwrap().degrees(), 90);
        // As scenery when told.
        let (placed, _) = ws.place_along("chest", &[vec2(4.0 * ts, 9.0 * ts), vec2(6.0 * ts, 9.0 * ts)], Some(ts), 0, Some(true), None).unwrap();
        ws.history_frame(None);
        assert!(matches!(placed[0], Selection::Scenery(_)));
        // The command: tiles (a whole number is the tile's middle), a spacing, a turn, a corner.
        let n = ws.doc.as_ref().unwrap().map.decor.len();
        let said = ws.run_line("map.along prop cliff 2 15 6 15 6 18 1 turn 180 scenery").unwrap();
        ws.history_frame(None);
        assert!(said.starts_with("Placed 7 Cliff as scenery along a line"), "{said}");
        let map = &ws.doc.as_ref().unwrap().map;
        assert_eq!(map.decor.len(), n + 7);
        assert!(map.decor[n..].iter().all(|d| d.degrees() == 180 || d.degrees() == 270), "turned 180 more");
        assert_eq!(map.decor[n].x, (2.5 * ts + 0.5 * ts) as i32, "the first piece's middle half a tile on");
        assert!(ws.run_line("map.along item potion 1 1 4 1").unwrap_err().contains("only props"));
        assert!(ws.run_line("map.along prop cliff 1 1").unwrap_err().contains("two points"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
