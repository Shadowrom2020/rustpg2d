//! The tests of the field's making and mending.

use super::*;

use crate::map::Map;

fn kinds(water: &[u8], deck: &[u8]) -> Kinds {
    let mut k = Kinds { water: [false; 256], deck: [false; 256], bed: [0; 256], surf: [false; 256] };
    for &v in water {
        k.water[v as usize] = true;
    }
    for &v in deck {
        k.deck[v as usize] = true;
    }
    k
}

fn map_of(w: u32, h: u32) -> Map {
    let mut m = Map::new("m", w, h);
    m.ground = Ground::new(w, h);
    m.ground.fill(1);
    m
}

fn decor(m: &mut Map, x: i32, y: i32) {
    m.decor.push(crate::decor::Decor { def: 0, x, y, flip: false, state: 0, layer: Default::default(), angle: 0 });
}

#[test]
fn what_stands_on_a_deck_is_not_in_the_water() {
    use crate::defs::{PropDef, WalkOn};
    let mut db = crate::defs::Database::default();
    db.props.push(PropDef { hitbox: [256.0, 96.0], walk_on: Some(WalkOn { height: 24.0, ..Default::default() }), ..PropDef::fresh("hull") });
    db.props.push(PropDef { hitbox: [16.0, 16.0], ..PropDef::fresh("barrel") });
    db.reindex();
    let mut m = map_of(64, 64);
    m.decor_defs = vec!["hull".into(), "barrel".into()];
    // The hull (its footprint 72..328 x 160..256), a barrel on its deck, one in the water beside it.
    decor(&mut m, 200, 256);
    for (x, y) in [(150, 220), (400, 220)] {
        m.decor.push(crate::decor::Decor { def: 1, x, y, flip: false, state: 0, layer: Default::default(), angle: 0 });
    }
    assert_eq!(decor_of(&m, &db), vec![(400, 220)], "the barrel in the water, not the hull nor the one on its deck");
    // (Without anything walked on, every decoration stands where it is.)
    assert_eq!(decor_of(&m, &crate::defs::Database::default()).len(), 3);
}

/// The field of `m` at `f` cells a texel.
fn made(m: &Map, k: &Kinds, f: u32) -> Option<Made> {
    build(&Inputs::of(m, &crate::defs::Database::default(), k, 8192), f).expect("it fits")
}

/// The field made over the whole map as one texture, a texel by a texel (as before: the
/// field made by blocks must hold the same numbers).
fn dense(map: &Map, kinds: &Kinds, f: u32) -> Option<Vec<[u8; 8]>> {
    let g = &map.ground;
    let (gw, gh) = g.size();
    if gw == 0 || gh == 0 {
        return None;
    }
    let (w, h) = (gw.div_ceil(f) as usize, gh.div_ceil(f) as usize);
    let px = (CELL * f) as f32;
    let n = w * h;
    let val: Vec<u8> = (0..n).map(|i| g.get(((i % w) as u32 * f + f / 2).min(gw - 1) as i32, ((i / w) as u32 * f + f / 2).min(gh - 1) as i32)).collect();
    let water: Vec<bool> = val.iter().map(|&v| kinds.water[v as usize]).collect();
    if !water.iter().any(|w| *w) {
        return None;
    }
    let neighbours = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
    };
    // The water and the decks joined to it; each texel's water material (a deck's: the nearest
    // water's).
    let mut mat: Vec<u8> = (0..n).map(|i| if water[i] { val[i] } else { 0 }).collect();
    let mut wet = water.clone();
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&i| water[i]).collect();
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i) {
            if !wet[j] && kinds.deck[val[j] as usize] {
                wet[j] = true;
                mat[j] = mat[i];
                queue.push_back(j);
            }
        }
    }
    // What stands in the water is a bank of its own.
    let mut open = wet.clone();
    for d in &map.decor {
        let (cx, cy) = (d.x as f32 / px, d.y as f32 / px);
        let (ix, iy) = (cx.floor() as i64, cy.floor() as i64);
        if ix < 0 || iy < 0 || ix >= w as i64 || iy >= h as i64 || !wet[iy as usize * w + ix as usize] {
            continue;
        }
        let r = (STANDING / px).max(0.5);
        let reach = r.ceil() as i64;
        for y in iy - reach..=iy + reach {
            for x in ix - reach..=ix + reach {
                if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() <= r + 0.5 {
                    open[y as usize * w + x as usize] = false;
                }
            }
        }
    }
    // Signed distances (world pixels; below zero outside), half a texel in from the texels' middles:
    // the shore lies between a wet texel and a dry one.
    let far = 4096.0;
    let signed = |inside: &[bool]| -> Vec<f32> {
        let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
        let din = crate::ground::distances_to_outside(inside, w, h, far);
        let dout = crate::ground::distances_to_outside(&outside, w, h, far);
        (0..n).map(|i| if inside[i] { (din[i] - 0.5) * px } else { -(dout[i] - 0.5) * px }).collect()
    };
    let bank = signed(&wet);
    let dob = signed(&open);
    // The water's half width round each texel: the largest bank distance within four tiles.
    let r = (128.0 / px).ceil() as usize;
    let max_along = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let (k, len) = if horizontal { (x, w) } else { (y, h) };
                let (a, b) = (k.saturating_sub(r), (k + r).min(len - 1));
                out[y * w + x] = (a..=b).map(|j| if horizontal { src[y * w + j] } else { src[j * w + x] }).fold(0.0, f32::max);
            }
        }
        out
    };
    let half = max_along(&max_along(&bank, true), false);
    // The direction along the water: square to the bank distance's slope, its orientation averaged
    // round each texel (a structure tensor: the slopes from both banks agree there, so the middle
    // of a brook has no seam), then one way along each water.
    let at = |x: i64, y: i64, own: f32| if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 { own } else { bank[y as usize * w + x as usize] };
    let mut tensor = vec![[0.0f32; 3]; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !wet[i] {
                continue;
            }
            let (xi, yi) = (x as i64, y as i64);
            let gx = at(xi + 1, yi, bank[i]) - at(xi - 1, yi, bank[i]);
            let gy = at(xi, yi + 1, bank[i]) - at(xi, yi - 1, bank[i]);
            tensor[i] = [gx * gx, gx * gy, gy * gy];
        }
    }
    let rb = ((24.0 / px).ceil() as usize).max(1);
    for _ in 0..2 {
        for horizontal in [true, false] {
            let old = tensor.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    if !wet[i] {
                        continue;
                    }
                    let (k, len) = if horizontal { (x, w) } else { (y, h) };
                    let mut s = [0.0f32; 3];
                    for j in k.saturating_sub(rb)..=(k + rb).min(len - 1) {
                        let o = if horizontal { y * w + j } else { j * w + x };
                        if wet[o] {
                            for c in 0..3 {
                                s[c] += old[o][c];
                            }
                        }
                    }
                    tensor[i] = s;
                }
            }
        }
    }
    let mut t = vec![Vec2::ZERO; n];
    for i in 0..n {
        let [a, b, c] = tensor[i];
        if wet[i] && a + c > 1e-6 {
            let th = 0.5 * (2.0 * b).atan2(a - c);
            t[i] = vec2(-th.sin(), th.cos());
        }
    }
    // The bodies of water and their widest places, then the ways they run (`flow_ways`, on a
    // grid of every block: what it makes there is what the blocks' grid must make too).
    assert!(!kinds.surf.iter().any(|s| *s), "(the shore of a sea with surf isn't made here)");
    let mut comp = vec![u32::MAX; n];
    let mut widest: Vec<(f32, usize)> = Vec::new();
    for start in 0..n {
        if !wet[start] || comp[start] != u32::MAX {
            continue;
        }
        let id = widest.len() as u32;
        let mut best = (bank[start], start);
        comp[start] = id;
        queue.push_back(start);
        while let Some(i) = queue.pop_front() {
            if bank[i] > best.0 {
                best = (bank[i], i);
            }
            for j in neighbours(i) {
                if wet[j] && comp[j] == u32::MAX {
                    comp[j] = id;
                    queue.push_back(j);
                }
            }
        }
        widest.push(best);
    }
    let (bw, bh) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
    let grid = Grid::new(w, h, bw, bh, &vec![true; bw * bh]);
    let at_grid = |i: usize| grid.idx((i % w) as i64, (i / w) as i64).expect("in the grid");
    let gn = grid.len();
    let (mut gcomp, mut ghalf, mut gt) = (vec![u32::MAX; gn], vec![0.0f32; gn], vec![Vec2::ZERO; gn]);
    for i in 0..n {
        let g = at_grid(i);
        (gcomp[g], ghalf[g], gt[g]) = (comp[i], half[i], t[i]);
    }
    let gwidest: Vec<(f32, usize)> = widest.iter().map(|&(b, i)| (b, at_grid(i))).collect();
    let order: Vec<usize> = (0..n).map(at_grid).collect();
    let gruns = flow_ways(&grid, &order, &gcomp, &gwidest, &ghalf, &mut gt, px, &map.water_ways);
    let mut runs = vec![0.0f32; n];
    for i in 0..n {
        let g = at_grid(i);
        (t[i], runs[i]) = (gt[g], gruns[g]);
    }
    // The ground seen through the water: its material's bed, or the nearest ground at the bank.
    let mut bed = vec![0u8; n];
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&i| !wet[i] && val[i] != 0).collect();
    for &i in &queue {
        bed[i] = val[i];
    }
    let mut reached = vec![false; n];
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i) {
            if wet[j] && !reached[j] {
                reached[j] = true;
                bed[j] = bed[i];
                queue.push_back(j);
            }
        }
    }
    let mut bytes = vec![0u8; 2 * n * 4];
    let byte = |v: f32| (v + BELOW).round().clamp(0.0, 255.0) as u8;
    for i in 0..n {
        let (x, y) = (i % w, i / w);
        let (l, r) = ((y * 2 * w + x) * 4, (y * 2 * w + w + x) * 4);
        bytes[l] = byte(bank[i]);
        bytes[l + 1] = byte(dob[i]);
        bytes[l + 3] = 255;
        bytes[r] = 128;
        bytes[r + 1] = 128;
        if !wet[i] {
            continue;
        }
        let stream = 1.0 - smoothstep(STREAM.0, STREAM.1, half[i]);
        bytes[l + 2] = (stream * (bank[i] / half[i].max(1.0)).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        bytes[l + 3] = (runs[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        bytes[r] = (t[i].x * 127.0 + 128.0).round() as u8;
        bytes[r + 1] = (t[i].y * 127.0 + 128.0).round() as u8;
        bytes[r + 2] = mat[i];
        let own = kinds.bed[mat[i] as usize];
        bytes[r + 3] = if own != 0 { own } else { bed[i] };
    }
    Some((0..n).map(|i| {
        let (x, y) = (i % w, i / w);
        let (l, r) = ((y * 2 * w + x) * 4, (y * 2 * w + w + x) * 4);
        [bytes[l], bytes[l + 1], bytes[l + 2], bytes[l + 3], bytes[r], bytes[r + 1], bytes[r + 2], bytes[r + 3]]
    }).collect())
}

/// No water: no field. A stream across a meadow: its distance to the bank grows to its middle,
/// its direction runs along it (one way all along), it runs fastest in its middle, and its bed
/// is the meadow beside it.
#[test]
fn a_stream_runs_along_its_course() {
    let mut m = map_of(20, 12);
    assert!(made(&m, &kinds(&[2], &[]), 1).is_none());
    // Water from x 0 to 640, y 160 .. 224 (two tiles wide).
    m.ground.paint_rect((0.0, 160.0), (639.0, 223.0), 2);
    let f = made(&m, &kinds(&[2], &[]), 1).expect("a field");
    assert_eq!((f.w, f.h, f.px), (80, 48, 8.0));
    let (mid, _, share_mid) = f.at(40, 24);
    let (near, _, share_near) = f.at(40, 20);
    let (dry, ..) = f.at(40, 10);
    assert!(mid > near && near > 0.0 && dry < 0.0, "{mid} {near} {dry}");
    assert!(share_mid > share_near && share_mid > 0.8, "{share_mid} {share_near}");
    let mut dirs = Vec::new();
    for x in 5..75 {
        for y in [21, 24, 26] {
            let (d, mat, bed) = f.dir(x, y);
            assert_eq!((mat, bed), (2, 1));
            assert!(d.x.abs() > 0.95, "along the stream at {x},{y}: {d}");
            dirs.push(d.x.signum());
        }
    }
    assert!(dirs.iter().all(|s| *s == dirs[0]), "one way all along");
}

/// The ways the water runs (0.42, the maintainer's decisions of 2026-12-18): closed water is
/// still (a round pond of a flowing material doesn't circulate), a brook crossing the map runs
/// one way all along toward its south or east edge, the way set on it turns it (or stills it), a
/// brook into a pond runs into the pond and the pond stays still.
#[test]
fn closed_water_is_still_and_a_way_set_is_honoured() {
    use crate::map::{WaterFlow, WaterWay};
    let k = kinds(&[2], &[]);
    // A round pond in the middle of the map: still everywhere.
    let mut m = map_of(30, 30);
    m.ground.paint_circle((480.0, 480.0), 200.0, 2);
    let f = made(&m, &k, 1).expect("a field");
    let wet: Vec<(usize, usize)> = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).filter(|&(x, y)| f.wet(x as i64, y as i64)).collect();
    assert!(wet.len() > 1000);
    assert!(wet.iter().all(|&(x, y)| f.runs(x, y) == 0.0), "a closed pond is still");
    // A narrow pond (a canal closed at both ends) is still too, however narrow.
    let mut m = map_of(40, 20);
    m.ground.paint_rect((100.0, 300.0), (1100.0, 340.0), 2);
    let f = made(&m, &k, 1).expect("a field");
    assert!((15..135).all(|x| f.runs(x, 40) == 0.0), "a closed canal is still");
    // A brook from the north edge to the south edge (two tiles wide): it runs, one way all along,
    // south by default.
    let mut m = map_of(20, 40);
    m.ground.paint_rect((300.0, 0.0), (363.0, 1279.0), 2);
    let downs = |f: &Made| -> Vec<f32> {
        (10..150).step_by(7).map(|y| {
            assert!(f.runs(42, y) > 0.5, "the brook runs at {y}: {}", f.runs(42, y));
            let (d, ..) = f.dir(42, y);
            assert!(d.y.abs() > 0.9, "along the brook at {y}: {d}");
            d.y.signum()
        }).collect()
    };
    let f = made(&m, &k, 1).expect("a field");
    assert!(downs(&f).iter().all(|s| *s > 0.0), "south by default");
    // The way set on it: north (a point in the brook, 0 degrees), then south again, then still.
    m.water_ways = vec![WaterWay { at: (10.5, 20.0), way: WaterFlow::Toward(0.0) }];
    let f = made(&m, &k, 1).expect("a field");
    assert!(downs(&f).iter().all(|s| *s < 0.0), "north as set");
    m.water_ways = vec![WaterWay { at: (10.0, 3.0), way: WaterFlow::Toward(170.0) }];
    let f = made(&m, &k, 1).expect("a field");
    assert!(downs(&f).iter().all(|s| *s > 0.0), "south as set");
    m.water_ways = vec![WaterWay { at: (10.0, 30.0), way: WaterFlow::Still }];
    let f = made(&m, &k, 1).expect("a field");
    assert!((0..160).all(|y| f.runs(42, y) == 0.0), "still as set");
    // A point a little off the water (within a tile) still names it; one far off names nothing.
    m.water_ways = vec![WaterWay { at: (8.5, 20.0), way: WaterFlow::Toward(0.0) }];
    assert!(downs(&made(&m, &k, 1).expect("a field")).iter().all(|s| *s < 0.0), "a point beside the brook");
    m.water_ways = vec![WaterWay { at: (2.0, 20.0), way: WaterFlow::Toward(0.0) }];
    assert!(downs(&made(&m, &k, 1).expect("a field")).iter().all(|s| *s > 0.0), "a point far off: as without");
    // A brook from the north edge into a pond: it runs south into the pond, the pond is still.
    let mut m = map_of(30, 40);
    m.ground.paint_rect((460.0, 0.0), (500.0, 700.0), 2);
    m.ground.paint_circle((480.0, 900.0), 260.0, 2);
    let f = made(&m, &k, 1).expect("a field");
    for y in (5..60).step_by(5) {
        let (d, ..) = f.dir(60, y);
        assert!(f.runs(60, y) > 0.5 && d.y > 0.9, "into the pond at {y}: {} {d}", f.runs(60, y));
    }
    assert_eq!(f.runs(60, 112), 0.0, "the pond's middle is still");
}

/// The ground beside a sea with surf knows the sea's material (its shader runs the surf up it);
/// beside other water it doesn't.
#[test]
fn the_shore_of_a_sea_with_surf_knows_it() {
    let mut m = map_of(20, 20);
    m.ground.paint_rect((0.0, 320.0), (639.0, 639.0), 2);
    m.ground.paint_rect((0.0, 0.0), (100.0, 100.0), 3);
    let mut k = kinds(&[2, 3], &[]);
    k.surf[2] = true;
    let f = made(&m, &k, 1).expect("a field");
    // Two texels up the bank from the sea: its material; a pond's bank: none.
    assert_eq!(f.dir(40, 38).1, 2);
    assert!(f.at(40, 38).0 < 0.0);
    assert_eq!(f.dir(14, 15).1, 0);
    assert!(f.surf);
}

/// A pier's deck over the water counts as water going on under it; a deck alone on dry land
/// doesn't. A decoration standing in the water parts it (the distance to it is short there).
#[test]
fn decks_over_water_and_what_stands_in_it() {
    let mut m = map_of(20, 20);
    m.ground.paint_rect((0.0, 320.0), (639.0, 639.0), 2);
    m.ground.paint_rect((300.0, 240.0), (339.0, 400.0), 3);
    m.ground.paint_rect((40.0, 40.0), (79.0, 79.0), 3);
    decor(&mut m, 500, 500);
    let f = made(&m, &kinds(&[2], &[3]), 1).expect("a field");
    let (under, ..) = f.at(40, 42);
    assert!(under > 0.0, "the deck's cells over the water: {under}");
    let (lone, ..) = f.at(7, 7);
    assert!(lone < 0.0, "a deck on dry land: {lone}");
    let (bank, standing, _) = f.at(62, 62);
    assert!(bank > 50.0 && standing < 8.0, "{bank} {standing}");
}

/// Maps with water of every shape: ponds, a stream through the edge, a pier, a lake larger than
/// the distances a byte keeps, water at every edge, islands, a deck reaching onto the land,
/// decorations in and beside it; their sizes no multiple of a block.
fn shapes() -> Vec<(Map, Kinds)> {
    let k = kinds(&[2, 4], &[3]);
    let mut out = Vec::new();
    let mut m = map_of(37, 29);
    m.ground.paint_rect((40.0, 40.0), (300.0, 200.0), 2);
    m.ground.paint_rect((0.0, 500.0), (1183.0, 560.0), 4);
    m.ground.paint_rect((600.0, 0.0), (640.0, 927.0), 2);
    m.ground.paint_rect((620.0, 480.0), (700.0, 600.0), 3);
    m.ground.paint_rect((700.0, 560.0), (900.0, 590.0), 3);
    m.ground.paint_rect((100.0, 100.0), (130.0, 120.0), 1);
    for (x, y) in [(150, 150), (620, 300), (1000, 530), (603, 700), (5, 5)] {
        decor(&mut m, x, y);
    }
    out.push((m, k.clone()));
    // A lake wider than 480 pixels with an island, a brook into it, water at the corner.
    let mut m = map_of(70, 45);
    m.ground.paint_rect((200.0, 200.0), (1500.0, 1300.0), 2);
    m.ground.paint_rect((700.0, 600.0), (800.0, 700.0), 1);
    m.ground.paint_rect((1500.0, 700.0), (2239.0, 740.0), 2);
    m.ground.paint_rect((2100.0, 1300.0), (2239.0, 1439.0), 4);
    for i in 0..40 {
        decor(&mut m, 210 + i * 33, 220 + (i * 71) % 1000);
    }
    out.push((m, k.clone()));
    // Water everywhere but a few cells.
    let mut m = map_of(20, 17);
    m.ground.fill(2);
    m.ground.paint_rect((300.0, 300.0), (330.0, 310.0), 1);
    out.push((m, k));
    out
}

/// The field made by blocks holds the numbers of one made over the whole map, at a texel a cell
/// and coarser, and its pages show each block's neighbours round it (the filtering at a block's
/// edge reads what the whole map's texture would): on made-up maps and the example's own.
#[test]
fn the_field_by_blocks_is_the_whole_maps() {
    let mut cases = shapes();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
    let project = crate::project::Project::load(&root).expect("the example loads");
    for name in ["harbour", "village", "forest", "gull_isle", "wayside", "mine_depths", "ship_deck"] {
        let m = crate::map::io::load(&root.join(format!("maps/{name}.map"))).expect("the map loads");
        let mut k = kinds(&[], &[]);
        for (i, id) in m.materials.iter().enumerate() {
            if let Some(d) = project.db.material(id) {
                k.water[i + 1] = d.water.is_some();
                k.deck[i + 1] = d.lies_over;
            }
        }
        cases.push((m, k));
    }
    for (m, k) in &cases {
        for f in [1, 2, 3] {
            let want = dense(m, k, f).expect("water");
            let mut got = made(m, k, f).expect("water");
            assert_eq!(got.w * got.h, want.len());
            for y in 0..got.h {
                for x in 0..got.w {
                    assert_eq!(got.texel(x, y), want[y * got.w + x], "{} at {f} cells a texel: texel {x},{y}", m.name);
                }
            }
            for by in 0..got.bh {
                for bx in 0..got.bw {
                    if got.page[by * got.bw + bx] != 0 {
                        assert!(!got.border(bx, by), "{}: block {bx},{by}'s page shows its neighbours", m.name);
                    }
                }
            }
            // (The shared page is all dry.)
            let p0 = got.page_bytes(0).2;
            assert!(p0.chunks(4).enumerate().all(|(i, t)| t == if i % (2 * PAGE) < PAGE { &DRY[..4] } else { &DRY[4..] }));
        }
    }
}

/// Decorations come, go and move in the water and beside it: the field mended round them is
/// the field made anew, byte for byte (its pages too); what didn't move in the water changes
/// nothing.
#[test]
fn mending_is_making_anew() {
    for (mut m, k) in shapes() {
        let mut field = made(&m, &k, 1).expect("water");
        // Beside the water: nothing.
        decor(&mut m, 1, 1);
        if !field.wet(0, 0) {
            assert_eq!(field.restand(&decor_of(&m, &crate::defs::Database::default())), Some(Vec::new()), "{}", m.name);
        }
        let steps: [&dyn Fn(&mut Map); 4] = [
            &|m| {
                decor(m, 160, 170);
                decor(m, 1210, 1000);
                decor(m, 700, 10);
                decor(m, 2200, 1350);
            },
            &|m| {
                m.decor.remove(0);
            },
            &|m| {
                if let Some(d) = m.decor.last_mut() {
                    d.x += 40;
                }
            },
            &|m| m.decor.clear(),
        ];
        for step in steps {
            step(&mut m);
            let pages = field.restand(&decor_of(&m, &crate::defs::Database::default())).expect("mended");
            let fresh = made(&m, &k, 1).expect("water");
            assert!(field.bytes == fresh.bytes, "{}: mended as made anew", m.name);
            assert_eq!(field.standing, fresh.standing);
            assert!(pages.iter().all(|p| *p != 0));
        }
    }
}

/// A field made to be mended at `f` cells a texel (`spare`: with room for more pages).
fn to_mend(m: &Map, k: &Kinds, f: u32, spare: bool) -> Made {
    let inp = Inputs::of(m, &crate::defs::Database::default(), k, 8192);
    let mut made = build_with(&inp, f, spare).expect("it fits").expect("water");
    made.inputs = Some(Box::new(inp));
    made
}

/// `got` holds what a field made anew of `m` holds: every texel, the water, what stands in it,
/// which blocks share the dry page; its pages show their neighbours round them, the dry page is
/// dry.
fn as_made_anew(got: &Made, m: &Map, k: &Kinds, what: &str) {
    let want = build(&Inputs::of(m, &crate::defs::Database::default(), k, 8192), got.f).expect("it fits").expect("water");
    assert_eq!((got.w, got.h, got.bw, got.bh), (want.w, want.h, want.bw, want.bh), "{what}");
    for y in 0..got.h {
        for x in 0..got.w {
            assert_eq!(got.texel(x, y), want.texel(x, y), "{what}: texel {x},{y}");
            assert_eq!(got.wet(x as i64, y as i64), want.wet(x as i64, y as i64), "{what}: water at {x},{y}");
        }
    }
    assert_eq!(got.standing, want.standing, "{what}: what stands in the water");
    assert_eq!(got.core, want.core, "{what}: the blocks with water");
    let mut pages = got.clone();
    for by in 0..got.bh {
        for bx in 0..got.bw {
            let b = by * got.bw + bx;
            assert_eq!(got.page[b] == 0, want.page[b] == 0, "{what}: block {bx},{by}'s page");
            if got.page[b] != 0 {
                assert!(!pages.border(bx, by), "{what}: block {bx},{by}'s page shows its neighbours");
            }
        }
    }
    let p0 = got.page_bytes(0).2;
    assert!(p0.chunks(4).enumerate().all(|(i, t)| t == if i % (2 * PAGE) < PAGE { &DRY[..4] } else { &DRY[4..] }), "{what}: the dry page");
}

/// Mends `field` for what changed of `m`'s ground and decorations; checks that the pages and the
/// table it says changed are all that changed of its texture. False when it couldn't be mended
/// (it is made anew then, with room for more pages).
fn regrid_checked(field: &mut Made, m: &Map, what: &str) -> Option<Mended> {
    let before = field.bytes.clone();
    let (changes, edit) = m.ground.changes_since(field.ground().expect("its ground")).expect("a copy");
    let Some(out) = field.regrid(changes, edit, &decor_of(m, &crate::defs::Database::default())) else {
        let inp = field.take_inputs().expect("what it was made of");
        assert_eq!(*inp.ground, m.ground, "{what}: the changes are in what it was made of");
        *field = build_to_mend(inp).expect("water");
        return None;
    };
    let (tw, bh) = (field.tex_w, field.bh);
    let table = |b: &[u8]| (0..bh).flat_map(|y| b[y * tw * 4..y * tw * 4 + field.bw * 4].to_vec()).collect::<Vec<u8>>();
    assert_eq!(table(&before) != table(&field.bytes), out.table, "{what}: the table changed as it says");
    for p in 1..field.capacity() as u32 {
        let (ox, oy) = field.page_at(p);
        let differs = (oy..oy + PAGE).any(|y| before[(y * tw + ox) * 4..(y * tw + ox + 2 * PAGE) * 4] != field.bytes[(y * tw + ox) * 4..(y * tw + ox + 2 * PAGE) * 4]);
        assert!(!differs || out.pages.contains(&p), "{what}: page {p} changed and wasn't said");
    }
    Some(out)
}

/// The ground painted a stroke at a time (water at a bank, ground into the water, a new pond, a
/// deck, a stroke across chunks, a lake let go of, a stroke far from any water, strokes undone,
/// decorations moved with a stroke): the field mended block by block holds what a field made
/// anew holds, a texel for a texel, at a texel a cell and coarser, with room for more pages and
/// without (then it is made anew when its texture is full); the card is sent every page that
/// changed. A stroke that reaches no water nor its ring makes nothing again.
/// A named stroke: it paints a map and gives what undoes it.
type Stroke = (&'static str, Box<dyn Fn(&mut Map) -> Vec<(i32, i32, u8)>>);

#[test]
fn regrid_is_making_anew() {
    let strokes: Vec<Stroke> = vec![
        ("water at a bank", Box::new(|m: &mut Map| m.ground.paint_circle((300.0, 120.0), 24.0, 2))),
        ("ground into the water", Box::new(|m: &mut Map| m.ground.paint_circle((150.0, 100.0), 30.0, 1))),
        ("a new pond", Box::new(|m: &mut Map| m.ground.paint_rect((800.0, 100.0), (900.0, 160.0), 2))),
        ("a deck", Box::new(|m: &mut Map| m.ground.paint_rect((640.0, 300.0), (700.0, 330.0), 3))),
        ("across chunks", Box::new(|m: &mut Map| m.ground.paint_line((900.0, 530.0), (1150.0, 540.0), 30.0, 1))),
        ("a lake let go of", Box::new(|m: &mut Map| m.ground.paint_rect((200.0, 200.0), (1500.0, 1300.0), 1))),
        ("water joining two", Box::new(|m: &mut Map| m.ground.paint_line((300.0, 120.0), (620.0, 120.0), 20.0, 4))),
    ];
    let mut remade = 0;
    for (n, (base, k)) in shapes().into_iter().enumerate() {
        for (f, spare) in [(1, true), (1, false), (2, true)] {
            let mut m = base.clone();
            let mut field = to_mend(&m, &k, f, spare);
            let mut undo = Vec::new();
            for (name, stroke) in &strokes {
                let what = format!("{} at {f}, spare {spare}: {name}", m.name);
                let old = stroke(&mut m);
                undo.push(old);
                if regrid_checked(&mut field, &m, &what).is_none() {
                    remade += 1;
                }
                as_made_anew(&field, &m, &k, &what);
            }
            // A decoration in the water moves with a stroke beside it.
            decor(&mut m, 620, 300);
            m.decor[0].x += 24;
            m.ground.paint_circle((600.0, 260.0), 12.0, 1);
            regrid_checked(&mut field, &m, "decorations and a stroke");
            as_made_anew(&field, &m, &k, &format!("{} at {f}: decorations and a stroke", m.name));
            // Undone, stroke by stroke (the cells set back as the editor's undo sets them).
            while let Some(old) = undo.pop() {
                for (x, y, v) in old {
                    m.ground.set(x, y, v);
                }
                let what = format!("{} at {f}, spare {spare}: undone to {}", m.name, undo.len());
                regrid_checked(&mut field, &m, &what);
                as_made_anew(&field, &m, &k, &what);
            }
            if n == 0 && f == 1 {
                // Far from the water and its ring: nothing made again, nothing sent.
                let far = m.ground.paint_circle((1000.0, 120.0), 16.0, 5);
                assert!(!far.is_empty());
                let out = regrid_checked(&mut field, &m, "far").expect("mended");
                assert_eq!((out.blocks, out.pages.len(), out.table), (0, 0, false), "a stroke far from the water");
                as_made_anew(&field, &m, &k, "far");
            }
        }
    }
    assert!(remade > 0, "a full texture was made anew at least once");
    // Strokes anywhere, of any value (water, ground, deck, none), some with a decoration placed.
    let mut seed = 7u64;
    let mut next = move |n: u32| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % n as u64) as u32
    };
    for (base, k) in shapes() {
        for (f, spare) in [(1, true), (3, false)] {
            let mut m = base.clone();
            let mut field = to_mend(&m, &k, f, spare);
            let (w, h) = (m.width * 32, m.height * 32);
            for step in 0..30 {
                let (x, y) = (next(w) as f32, next(h) as f32);
                let v = [0, 1, 2, 3, 4, 5][next(6) as usize];
                match next(3) {
                    0 => m.ground.paint_circle((x, y), 8.0 + next(120) as f32, v),
                    1 => m.ground.paint_rect((x, y), (x + next(400) as f32, y + next(60) as f32), v),
                    _ => m.ground.paint_line((x, y), (next(w) as f32, next(h) as f32), 8.0 + next(40) as f32, v),
                };
                if next(4) == 0 {
                    decor(&mut m, next(w) as i32, next(h) as i32);
                }
                let what = format!("{} at {f}: random stroke {step}", m.name);
                if build(&Inputs::of(&m, &crate::defs::Database::default(), &k, 8192), f).expect("it fits").is_none() {
                    // (No water left: the renderer draws none and makes the next field anew.)
                    let (changes, edit) = m.ground.changes_since(field.ground().expect("its ground")).expect("a copy");
                    assert!(field.regrid(changes, edit, &decor_of(&m, &crate::defs::Database::default())).is_none_or(|o| o.dry), "{what}: no water left");
                    m.ground.paint_rect((40.0, 40.0), (100.0, 100.0), 2);
                    field = to_mend(&m, &k, f, spare);
                    continue;
                }
                regrid_checked(&mut field, &m, &what);
                as_made_anew(&field, &m, &k, &what);
            }
        }
    }
}

/// A field whose texture would be larger than the device takes is made coarser.
#[test]
fn a_field_too_large_is_made_coarser() {
    let (m, k) = shapes().swap_remove(1);
    let mut inp = Inputs::of(&m, &crate::defs::Database::default(), &k, 8192);
    let fine = build(&inp, 1).expect("fits").expect("water");
    // (A side whose square holds less than the fine field's texture: no layout of its pages fits.)
    inp.side = ((fine.tex_w * fine.tex_h) as f64).sqrt() as u32 - 1;
    assert!(build(&inp, 1).is_err());
    let coarser = build_fitting(&inp, 1).expect("water");
    assert!(coarser.f >= 2 && coarser.tex_w <= inp.side as usize && coarser.tex_h <= inp.side as usize, "{} {}x{}", coarser.f, coarser.tex_w, coarser.tex_h);
}

/// The sizes of the example's fields (`cargo test -p rustpg-engine --lib field_sizes -- --ignored
/// --nocapture`): texels, pages, the texture's bytes, the time to make each.
#[test]
#[ignore]
fn field_sizes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
    let project = crate::project::Project::load(&root).expect("the example loads");
    let mut names: Vec<_> = std::fs::read_dir(root.join("maps")).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    for p in names {
        let m = crate::map::io::load(&p).unwrap();
        let mut k = kinds(&[], &[]);
        for (i, id) in m.materials.iter().enumerate() {
            if let Some(d) = project.db.material(id) {
                k.water[i + 1] = d.water.is_some();
                k.deck[i + 1] = d.lies_over;
            }
        }
        if !k.water.iter().any(|w| *w) {
            continue;
        }
        let inp = Inputs::of(&m, &crate::defs::Database::default(), &k, 8192);
        let t = std::time::Instant::now();
        let f = build_fitting(&inp, 1);
        let took = t.elapsed();
        let (gw, gh) = m.ground.size();
        let old = gw.max(gh).div_ceil(1024).max(1);
        let old_bytes = (gw.div_ceil(old) * gh.div_ceil(old) * 8) as usize;
        match f {
            Some(f) => println!("{}: cells {gw}x{gh} f={} pages={} texture {}x{} = {:.2} MB (before: {:.2} MB at f={old}) made in {:.0} ms", m.name, f.f, f.pages(), f.tex_w, f.tex_h, f.size() as f64 / 1048576.0, old_bytes as f64 / 1048576.0, took.as_secs_f64() * 1000.0),
            None => println!("{}: none", m.name),
        }
        if let Some(c) = coarse(gw, gh) {
            let t = std::time::Instant::now();
            let f = build_fitting(&inp, c).unwrap();
            println!("  coarse f={} {:.2} MB in {:.0} ms", f.f, f.size() as f64 / 1048576.0, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
