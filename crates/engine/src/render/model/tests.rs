//! The tests of the models: loading and letting go, texture detail, gear, poses.

use super::*;
use crate::defs::ClipMap;

fn loaded() -> Loaded {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let def = ModelDef { clips: vec![ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None, as_made: false }], ..ModelDef::new("m", "models/m.glb") };
    Loaded::of(std::sync::Arc::new(read_one(&def, &[], &|_| Ok(glb.clone())).unwrap()))
}

/// Loaded on demand: what the map needs at once, the rest beside the frame; a model asked for
/// twice is read once, a broken one is said once and stays missing (drawn as nothing, never
/// an error); every answer is the one a model loaded at once gives.
#[test]
fn models_on_demand_are_read_once_and_a_broken_one_is_said_once() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    for id in ["a", "broken", "c", "d"] {
        db.models.push(ModelDef { clips: vec![ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None, as_made: false }], ..ModelDef::new(id, &format!("models/{id}.glb")) });
    }
    db.reindex();
    let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (r, bytes) = (reads.clone(), glb.clone());
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        r.lock().unwrap().push(p.to_string());
        if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(bytes.clone()) }
    });
    let at_once = Models::load(&db, &|p: &str| if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(glb.clone()) });
    let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[Need::Model("a".into())]);
    assert_eq!(reads.lock().unwrap().first().map(String::as_str), Some("models/a.glb"), "the map's needs are read first");
    for _ in 0..2 {
        assert!(m.has("a") && m.has("c") && m.has("d"));
        assert!(!m.has("broken"));
        assert_eq!(m.frame_size("c"), at_once.frame_size("c"));
        assert_eq!(m.cycle_seconds("d", "walk"), at_once.cycle_seconds("d", "walk"));
    }
    let start = std::time::Instant::now();
    while m.loading() > 0 && start.elapsed().as_secs() < 30 {
        std::thread::yield_now();
    }
    m.begin_frame();
    let reads = reads.lock().unwrap().clone();
    for id in ["a", "broken", "c", "d"] {
        assert_eq!(reads.iter().filter(|p| **p == format!("models/{id}.glb")).count(), 1, "{id} read once: {reads:?}");
    }
    let said = m.later_errors();
    assert_eq!(said.iter().filter(|e| e.starts_with("model broken:")).count(), 1, "{said:?}");
    assert_eq!(at_once.errors.iter().filter(|e| e.starts_with("model broken:")).count(), 1);
}

/// The editor's models: only what is asked for is read (nothing beside the frame for
/// nothing), a failure is told by the model's id, an edited definition of a model not loaded
/// yet is what it loads with, and every model can be checked without keeping it.
#[test]
fn models_loaded_when_asked_read_only_that_and_follow_edits() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    for id in ["a", "broken", "c", "d"] {
        db.models.push(ModelDef { height: 40.0, ..ModelDef::new(id, &format!("models/{id}.glb")) });
    }
    db.reindex();
    let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (r, bytes) = (reads.clone(), glb.clone());
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        r.lock().unwrap().push(p.to_string());
        if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(bytes.clone()) }
    });
    let mut m = Models::on_demand(&db, read, std::sync::Arc::new(|_| None));
    let read_now = || reads.lock().unwrap().clone();
    assert!(read_now().is_empty() && m.loading() == 0, "nothing read for nothing: {:?}", read_now());
    assert_eq!(m.loaded_count(), 1, "the mannequin only");
    // Asked for: that one, nothing beside the frame afterwards.
    m.need(&[Need::Model("a".into())]);
    assert!(m.is_loaded("a") && m.loading() == 0);
    assert_eq!(read_now(), ["models/a.glb"]);
    // A failure: said by its id; none for one that loaded or wasn't asked for.
    assert!(!m.has("broken"));
    assert!(m.error_of("broken").is_some_and(|e| e.starts_with("model broken:")), "{:?}", m.later_errors());
    assert_eq!((m.error_of("a"), m.error_of("c")), (None, None));
    // An edit of one not loaded yet: taken, and it loads as edited.
    let taller = ModelDef { height: 80.0, ..db.model("c").unwrap().clone() };
    assert!(m.set_def(&taller), "taken without reading anything");
    assert!(!read_now().contains(&"models/c.glb".to_string()));
    assert_eq!(m.def("c").map(|d| d.height), Some(80.0));
    // One loaded takes an edit in place, another file is read again (false: reload).
    assert!(m.set_def(&ModelDef { height: 60.0, ..taller.clone() }));
    assert_eq!(m.def("c").map(|d| d.height), Some(60.0));
    assert!(!m.set_def(&ModelDef { file: "models/d.glb".into(), ..taller }));
    assert_eq!(m.loaded_needs(), [Need::Model("a".into()), Need::Model("c".into())]);
    // Every model checked: read once more each, the broken one told, none of them kept.
    let held = m.loaded_count();
    let reader = |p: &str| if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(glb.clone()) };
    let failed = Models::check_all(&db, &reader, &|_| None, 2);
    assert_eq!(failed.len(), 1);
    assert!(failed[0].starts_with("model broken:"), "{failed:?}");
    assert_eq!(m.loaded_count(), held);
}

/// A definition edited while its model is being read beside the frame: the model arrives
/// as edited.
#[test]
fn a_model_edited_while_it_was_read_arrives_as_edited() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    db.models.push(ModelDef { height: 40.0, ..ModelDef::new("slow", "models/slow.glb") });
    db.reindex();
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    let (began_tx, began_rx) = std::sync::mpsc::channel::<()>();
    let (go, began) = (std::sync::Mutex::new(go_rx), std::sync::Mutex::new(began_tx));
    let read: Reader = std::sync::Arc::new(move |_: &str| {
        // (Read with the definition as it was, held until the test has edited it.)
        let _ = began.lock().unwrap().send(());
        let _ = go.lock().unwrap().recv_timeout(std::time::Duration::from_secs(20));
        Ok(glb.clone())
    });
    let mut m = Models::on_demand(&db, read, std::sync::Arc::new(|_| None));
    m.need_beside(&[Need::Model("slow".into())], 1);
    began_rx.recv_timeout(std::time::Duration::from_secs(20)).expect("a worker reads it");
    let start = std::time::Instant::now();
    assert!(m.set_def(&ModelDef { height: 90.0, ..db.model("slow").unwrap().clone() }));
    go_tx.send(()).unwrap();
    while m.loading() > 0 && start.elapsed().as_secs() < 20 {
        std::thread::yield_now();
    }
    m.begin_frame();
    assert!(m.is_loaded("slow"));
    assert_eq!(m.def("slow").map(|d| d.height), Some(90.0), "the edit made while it was read");
}

/// Above the budget, entering a map lets go of the models neither it nor the map before
/// needs; the map before keeps its own, one let go of is read again when a map asks for it,
/// and nothing more is loaded beside the frame. Below it nothing goes.
#[test]
fn models_only_a_left_map_needed_are_let_go_and_come_back() {
    use crate::defs::{ItemDef, ItemModel};
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    for id in ["inn", "forest", "cave", "rest"] {
        db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
    }
    db.items.push(ItemDef { model: Some(ItemModel::new("models/sword.glb")), ..ItemDef::fresh("sword") });
    db.reindex();
    let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let r = reads.clone();
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        r.lock().unwrap().push(p.to_string());
        Ok(glb.clone())
    });
    let model = |s: &str| Need::Model(s.into());
    let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("inn"), Need::Item("models/sword.glb".into())]);
    m.need(&[model("forest"), model("cave"), model("rest")]);
    let all = ["inn", "forest", "cave", "rest"];
    assert!(all.iter().all(|id| m.is_loaded(id)) && m.item_is_loaded("models/sword.glb"));
    // Below the budget: everything stays.
    assert_eq!(m.let_go(&db, &[model("inn")]), None);
    assert!(all.iter().all(|id| m.is_loaded(id)));
    // Above it (none at all here): the forest entered after the inn keeps both maps' models.
    m.set_let_go_above(0.0);
    let gone = m.let_go(&db, &[model("forest")]).expect("something was let go");
    assert_eq!((gone.models, gone.items), (2, 1), "the cave, the rest and the sword: {gone:?}");
    assert!(gone.mb > 0.0 && gone.kept_mb > 0.0, "{gone:?}");
    assert!(m.is_loaded("inn") && m.is_loaded("forest") && !m.is_loaded("cave") && !m.is_loaded("rest") && !m.item_is_loaded("models/sword.glb"));
    assert_eq!(m.loading(), 0, "nothing waits to be loaded beside the frame");
    // The cave entered: read again; the inn (two maps ago) goes, the forest stays.
    let before = reads.lock().unwrap().len();
    m.need(&[model("cave")]);
    assert_eq!(reads.lock().unwrap().len(), before + 1, "the cave read again");
    m.let_go(&db, &[model("cave")]);
    assert!(m.is_loaded("cave") && m.is_loaded("forest") && !m.is_loaded("inn"));
    // Asked for by anything else: read then.
    assert!(m.has("rest") && m.is_loaded("rest"));
}

/// Models sharing one texture file that are let go together: what went and what stays add
/// up to what was held (a shared picture is counted by its share, which grows for those still
/// held as the others go: subtracting model by model once went below nothing and panicked).
#[test]
fn models_sharing_a_texture_are_let_go_with_a_right_count() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 1024, 1024);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&vec![77u8; 1024 * 1024 * 4]).unwrap();
    }
    let ids = ["a", "b", "c", "d", "e", "f"];
    let mut db = Database::default();
    for id in ids {
        db.models.push(ModelDef { texture: "models/textures/let_go_count.png".into(), ..ModelDef::new(id, &format!("models/{id}.glb")) });
    }
    db.reindex();
    let read: Reader = std::sync::Arc::new(move |p: &str| Ok(if p.ends_with(".png") { png.clone() } else { glb.clone() }));
    let model = |s: &str| Need::Model(s.into());
    let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
    m.need(&ids[1..].iter().map(|id| model(id)).collect::<Vec<_>>());
    assert!(ids.iter().all(|id| m.is_loaded(id)));
    let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
    // (Far bigger than the six meshes together, so the shares decide the count.)
    let picture = 1024 * 1024 * 4;
    let held = m.held_bytes();
    assert!(held > picture && held < 2 * picture, "the picture is held once for the six: {held}");
    assert_eq!(m.let_go(&db, &[model("a")]), None, "below the budget");
    m.set_let_go_above(0.0);
    let gone = m.let_go(&db, &[model("a")]).expect("five were let go");
    assert_eq!((gone.models, gone.items), (5, 0), "{gone:?}");
    let kept = m.held_bytes();
    assert!(kept > picture, "the one still held holds the whole picture now: {kept}");
    assert!((gone.kept_mb - mb(kept)).abs() < 1e-9 && (gone.mb - mb(held - kept)).abs() < 1e-9 && gone.mb > 0.0, "{gone:?} of {held}, {kept} kept");
}

/// The game lets go of a model's picture once its texture is on the card when nothing will read
/// it again: a model without colour features (one texture for every look and body); one with
/// colour features keeps it (a look may recolour it any time), and so does every model where
/// the pictures are shared with an editor. A picture several models share goes with the last
/// of them; a model let go of and needed again has its picture and its texture again; what is
/// held is counted as it is. Skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
#[test]
fn the_game_lets_go_of_a_picture_nothing_reads_again() {
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let png = |side: u32, grey: u8| {
            let mut png = Vec::new();
            {
                let mut e = png::Encoder::new(&mut png, side, side);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&[grey, grey, grey, 255].repeat((side * side) as usize)).unwrap();
            }
            png
        };
        // (Pictures of their own in this test: another test's of the same bytes would be shared.)
        let (alone, haired, shared) = (png(256, 31), png(256, 33), png(128, 47));
        let hair = crate::defs::ColorFeature { name: "hair".into(), shades: vec![[33, 33, 33]], colors: vec![], default: None, mask: String::new() };
        let mut db = Database::default();
        db.models.push(ModelDef { texture: "t/alone.png".into(), ..ModelDef::new("plain", "models/plain.glb") });
        db.models.push(ModelDef { texture: "t/haired.png".into(), features: vec![hair], ..ModelDef::new("haired", "models/haired.glb") });
        db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("one", "models/one.glb") });
        db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("two", "models/two.glb") });
        db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("body", "models/body.glb") });
        db.reindex();
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            Ok(match p {
                "t/alone.png" => alone.clone(),
                "t/haired.png" => haired.clone(),
                "t/shared.png" => shared.clone(),
                _ => glb.clone(),
            })
        });
        let all: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
        // (Held here while they load side by side: two threads meeting at a new picture would
        // each decode their own.)
        let once = shared_texture(&read("t/shared.png").unwrap()).unwrap();
        let mut m = Models::lazy(&db, read.clone(), std::sync::Arc::new(|_| None), &all);
        assert!(["one", "two", "body"].iter().all(|id| std::sync::Arc::ptr_eq(&m.texture_image(id).unwrap(), &once)));
        drop(once);
        assert!(m.lets_go_of_pictures, "the game's models, not shared with an editor");
        let picture = |m: &Models, id: &str| m.texture_image(id).map(|i| (i.width, i.height));

        // Without colour features: the picture goes with its texture made, which every look and
        // body then gets.
        assert_eq!(picture(&m, "plain"), Some((256, 256)));
        let before = m.held_bytes();
        let t = m.still_texture("plain").expect("its texture");
        assert_eq!(picture(&m, "plain"), None, "nothing reads it again");
        assert!(before - m.held_bytes() >= 256 * 256 * 4, "counted no more: {before} {}", m.held_bytes());
        let look = Appearance { model: "plain".into(), colors: [("hair".to_string(), [200, 10, 10])].into_iter().collect(), ..Default::default() };
        let l = m.get("plain").unwrap();
        assert!(texture_for(l, &look, None, 1.0) == Some(t.clone()) && texture_for(l, &look, Some(&m.get("body").unwrap().def), 1.0) == Some(t.clone()));
        assert!(texture_job(l, &look, None, 1.0).is_none() && m.still_job("plain").is_some_and(|j| j.picture.is_none()));
        assert_eq!(l.textures.borrow().len(), 1);
        // On the card as gfx counts it: every mipmap level.
        let gpu = |m: &Models| m.held().split(' ').find_map(|f| f.strip_prefix("gpu_mb=")).unwrap().parse::<f64>().unwrap();
        assert!(t.bytes() > 256 * 256 * 4 && gpu(&m) >= t.bytes() as f64 / (1024.0 * 1024.0) - 0.5);

        // With colour features: kept, whatever was made of it.
        m.still_texture("haired").expect("its texture");
        let red = Appearance { model: "haired".into(), ..look.clone() };
        let recoloured = texture_for(m.get("haired").unwrap(), &red, None, 1.0).expect("in a look's colours");
        assert!(recoloured != m.still_texture("haired").unwrap());
        assert_eq!(picture(&m, "haired"), Some((256, 256)), "a look may recolour it later");

        // A picture three models share goes with the last of them.
        let held = std::sync::Arc::downgrade(&m.texture_image("body").unwrap());
        for id in ["one", "two"] {
            m.still_texture(id).expect("its texture");
            assert!(held.upgrade().is_some(), "the body still holds it after {id}");
        }
        // (Worn as a piece: on another body, its one texture.)
        texture_for(m.get("body").unwrap(), &Appearance { model: "body".into(), ..Default::default() }, Some(&m.get("plain").unwrap().def), 1.0).expect("worn");
        assert!(held.upgrade().is_none(), "no one holds the shared picture any more");

        // Let go of and needed again: read again, its picture with it, and drawn again.
        m.set_let_go_above(0.0);
        assert!(m.let_go(&db, &[Need::Model("haired".into())]).is_some_and(|g| g.models >= 4));
        assert!(!m.is_loaded("plain"));
        m.need(&[Need::Model("plain".into())]);
        assert_eq!(picture(&m, "plain"), Some((256, 256)), "read again with its picture");
        assert!(m.still_texture("plain").is_some() && picture(&m, "plain").is_none());

        // Shared with an editor (its play-test): nothing goes.
        let kept = Models::lazy_with(&db, read, std::sync::Arc::new(|_| None), &all, false, true);
        for id in ["plain", "one", "two", "body"] {
            kept.still_texture(id).expect("its texture");
            assert!(picture(&kept, id).is_some(), "{id} kept");
        }
    });
    done.join().unwrap();
}

/// The game's buildings are built when a map that shows them is needed, not at the start; each
/// is exactly the model building them all at once makes (the editor's), also two houses that
/// join whichever is asked for first; let go of and needed again, it is built again; the sheets
/// read for them are let go of once those asked for are all in.
#[test]
fn buildings_are_built_when_a_map_needs_them_as_they_are_built_at_once() {
    use crate::defs::{BuildingShape, Join, PropDef, Ridge, TextureDef, TextureRef};
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 64, 64);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let bytes: Vec<u8> = (0..64 * 64).flat_map(|i: u32| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, (i * 7 % 251) as u8, 255]).collect();
        e.write_header().unwrap().write_image_data(&bytes).unwrap();
    }
    let mut db = Database::default();
    db.textures.push(TextureDef { id: "walls".into(), image: "textures/walls.png".into(), ..Default::default() });
    let shape = |joins: Vec<Join>, ridge: Ridge| BuildingShape { wall: TextureRef::new("walls", 0), roof_picture: TextureRef::new("walls", 1), gable: TextureRef::new("walls", 2), joins, ridge, ..Default::default() };
    let prop = |id: &str, shape: BuildingShape, hitbox: [f32; 2]| PropDef { building: Some(shape), hitbox, ..PropDef::fresh(id) };
    // A hall and a wing south of its east end (their roofs run into each other), a cottage alone.
    db.props.push(prop("hall", shape(vec![Join { prop: "wing".into(), at: [96.0, 160.0] }], Ridge::Auto), [224.0, 160.0]));
    db.props.push(prop("wing", shape(vec![Join { prop: "hall".into(), at: [-96.0, -160.0] }], Ridge::NorthSouth), [128.0, 160.0]));
    db.props.push(prop("cottage", shape(Vec::new(), Ridge::Auto), [96.0, 96.0]));
    db.reindex();
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let r = reads.clone();
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if p == "textures/walls.png" {
            Ok(png.clone())
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, p))
        }
    });
    let at_once = Models::load(&db, &|p| read(p));
    let [hall, wing, cottage] = ["hall", "wing", "cottage"].map(crate::building::model_id);
    let same = |m: &Models, id: &str| {
        let (a, b) = (m.get(id).expect("built"), at_once.get(id).expect("built at once"));
        // (Its pictures lie elsewhere: on the page it shares.)
        let points = |l: &Loaded| l.model.vertices.iter().map(|v| (v.pos, v.normal, v.color)).collect::<Vec<_>>();
        assert!(points(a) == points(b) && a.model.indices == b.model.indices && a.model.parts == b.model.parts, "{id}: its mesh");
        assert!(a.def.height == b.def.height && a.def.stand == b.def.stand && a.def.name == b.def.name, "{id}: its size");
        assert!(a.page.as_ref().is_some_and(|p| p.bytes() > 0) && a.image().is_none(), "{id}: its page");
        assert!(b.page.is_none() && b.image().is_some() && b.levels.borrow().is_some(), "{id}: a picture of its own");
    };
    let need = |id: &str| Need::Model(id.to_string());
    reads.store(0, std::sync::atomic::Ordering::SeqCst);
    let mut m = Models::lazy(&db, read.clone(), std::sync::Arc::new(|_| None), &[]);
    assert!(m.lets_go_of_pictures);
    assert!([&hall, &wing, &cottage].iter().all(|id| !m.is_loaded(id)), "nothing built before a map shows it");
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 0, "no sheet read for them");
    // The wing first, then the hall beside the frame: each as built at once, joined.
    m.need(&[need(&wing)]);
    assert!(m.is_loaded(&wing) && !m.is_loaded(&hall) && !m.is_loaded(&cottage));
    same(&m, &wing);
    m.need_beside(&[need(&hall)], 2);
    for _ in 0..3000 {
        m.begin_frame();
        if m.all_loaded(&[need(&hall)]) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(m.is_loaded(&hall) && !m.is_loaded(&cottage));
    same(&m, &hall);
    assert!(std::sync::Arc::ptr_eq(m.get(&hall).unwrap().page.as_ref().unwrap(), m.get(&wing).unwrap().page.as_ref().unwrap()), "one page for both");
    let kit = m.buildings.clone().unwrap();
    assert!(lock(&kit.sheets).is_empty() && lock(&kit.cuts).is_empty() && m.building_waits.borrow().is_empty(), "the sheets read for them let go of");
    // Counted as any model is.
    assert!(m.held().starts_with("models=3 ") && m.held_bytes() > 0, "{}", m.held());
    // Let go of with a map left, built again when needed again; asked for by anything else, built then.
    m.set_let_go_above(0.0);
    let gone = m.let_go(&db, &[]).expect("let go of");
    assert!(gone.models >= 2 && !m.is_loaded(&hall) && !m.is_loaded(&wing), "{gone:?}");
    m.need(&[need(&hall)]);
    same(&m, &hall);
    assert!(m.has(&cottage));
    same(&m, &cottage);
    // The cottage standing somewhere: a model of its own, once it has a place ([`Models::place`]), its prop's before.
    let there = crate::building::place_id("cottage", vec2(320.0, 640.0));
    assert!(m.all_loaded(&[need(&there)]) && !m.has(&there), "its prop's is there");
    m.place(&[need(&there)]);
    assert!(!m.all_loaded(&[need(&there)]));
    m.need(&[need(&there)]);
    let points = |id: &str| m.get(id).unwrap().model.vertices.iter().map(|v| v.pos).collect::<Vec<_>>();
    assert!(m.is_loaded(&there) && points(&there) != points(&cottage), "another house than its prop's");
    // Its shape edited: built again when asked for, at its place too, on the same page.
    let was = points(&there);
    let mut p = db.prop("cottage").unwrap().clone();
    p.building.as_mut().unwrap().height += 32.0;
    let changed = m.rebuild_some(std::slice::from_ref(&p), &db, &|_| None);
    assert!(changed.contains(&there) && changed.contains(&cottage) && !m.is_loaded(&there));
    assert_ne!(m.get(&there).unwrap().model.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(), was);
    assert!(std::sync::Arc::ptr_eq(m.get(&hall).unwrap().page.as_ref().unwrap(), m.get(&there).unwrap().page.as_ref().unwrap()));
    // No building any more: none of its models is left.
    p.building = None;
    m.rebuild_some(&[p], &db, &|_| None);
    assert!(!m.has(&there) && !m.has(&cottage));
    // The hall first this time, the first map's: built at the start, the wing the same after it.
    let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[need(&hall)]);
    assert!(m.is_loaded(&hall) && !m.is_loaded(&wing));
    same(&m, &hall);
    m.need(&[need(&wing)]);
    same(&m, &wing);
}

/// Models the workers had finished before a map's leftovers are let go (at the start: while
/// the sheets and sounds were read) are let go with them, not put in their places by the
/// next frame.
#[test]
fn models_a_worker_had_finished_are_let_go_too() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let ids = ["a", "b", "c", "d"];
    let mut db = Database::default();
    for id in ids {
        db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
    }
    db.reindex();
    let read: Reader = std::sync::Arc::new(move |_: &str| Ok(glb.clone()));
    let model = |s: &str| Need::Model(s.into());
    let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
    // The three others are made beside the frame and wait to be taken.
    let loader = m.loader.as_ref().unwrap();
    loader.work_for(30.0);
    for _ in 0..3000 {
        if loader.pending() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(loader.pending(), 0);
    assert!(m.is_loaded("a") && !m.is_loaded("b"), "waiting, not in their places yet");
    m.set_let_go_above(0.0);
    let gone = m.let_go(&db, &[model("a"), model("b")]).expect("two were let go");
    assert_eq!((gone.models, gone.items), (2, 0), "{gone:?}");
    m.begin_frame();
    assert_eq!(ids.map(|id| m.is_loaded(id)), [true, true, false, false], "what is shown stays, nothing arrives afterwards");
}

/// Loading the rest beside the frame stops once the models hold more than the budget, before
/// any map is entered again; what a map about to be entered asked for still comes.
#[test]
fn loading_beside_the_frame_stops_past_the_budget() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let ids = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let mut db = Database::default();
    for id in ids {
        db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
    }
    db.reindex();
    // (The rest isn't read through until the test has seen the loading stopped, however late its own thread gets its turn: with
    // reads that only slept, a busy machine once read the last of them before the first arrival was looked at. Three workers, so
    // one is free for what is asked for even when two took of the rest before it was asked; three of the rest at most are being
    // read then, and the last of them never is.)
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let waits = seen.clone();
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        if !["models/a.glb", "models/e.glb"].contains(&p) {
            for _ in 0..15000 {
                if waits.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        Ok(glb.clone())
    });
    let model = |s: &str| Need::Model(s.into());
    let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
    m.set_let_go_above(0.0);
    m.need_beside(&[model("e")], 3);
    for _ in 0..3000 {
        m.begin_frame();
        if m.is_loaded("e") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(m.rest_stopped.get());
    seen.store(true, std::sync::atomic::Ordering::SeqCst);
    for _ in 0..3000 {
        m.begin_frame();
        if m.loading() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    m.begin_frame();
    assert!(m.is_loaded("a") && m.is_loaded("e"), "the first map's and what the next one asked for");
    assert!(!m.is_loaded("h"), "the rest no longer loaded beside the frame");
}

/// Items lying on the ground, made from the example's kit models (no graphics device needed
/// to make them): a sword long and low, a potion standing, a coin pile at least
/// `LYING_MIN` across; an item without a loaded model isn't drawn in 3D.
#[test]
fn items_on_the_ground_are_still_models_lying_as_their_shape_says() {
    use crate::defs::{ItemDef, ItemModel};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example_project/");
    let item = |id: &str, file: &str, size: f32, grip: [f32; 3], axis: [f32; 3], front: [f32; 3]| ItemDef {
        model: Some(ItemModel { file: file.into(), grip, axis, size, front, hold: HoldStyle::Grip }),
        ..ItemDef::fresh(id)
    };
    let mut db = Database::default();
    db.items.push(item("sword", "models/sword.glb", 24.0, [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
    db.items.push(item("potion", "models/item_potion_healing.glb", 6.5, [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
    db.items.push(item("coin", "models/item_coins_gold.glb", 5.0, [3.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
    db.items.push(item("lost", "models/nowhere.glb", 5.0, [0.0; 3], [0.0, 1.0, 0.0], [0.0; 3]));
    db.reindex();
    let m = Models::load(&db, &|p| std::fs::read(format!("{root}{p}")));
    let [sword, potion, coin] = ["sword", "potion", "coin"].map(|id| m.lying_size(&db, id, Facing::Down).expect(id));
    // Long and low (a quarter longer than in the hand: about 30 px).
    assert!(sword.0.w.max(sword.0.h) > 24.0 && sword.1 <= 4.0, "{sword:?}");
    // Standing: taller than it is wide.
    assert!(potion.1 > potion.0.w.max(potion.0.h) * 0.8 && potion.1 >= 8.0, "{potion:?}");
    // Small things are at least LYING_MIN across, and low.
    assert!(coin.0.w.max(coin.0.h) >= LYING_MIN * 0.7 && coin.1 <= 4.0, "{coin:?}");
    assert!(!m.lies_in_3d(&db, "lost") && m.lying_size(&db, "lost", Facing::Down).is_none());
}

#[test]
fn a_long_body_is_pictured_from_the_side() {
    // The fixture is a thin upright bar: pictured from the front, like a person.
    let mut l = loaded();
    assert!(!l.long);
    // Laid along z it is a body long from nose to tail.
    for v in l.model.vertices.iter_mut() {
        v.pos = vec3(v.pos.x, v.pos.z, v.pos.y);
    }
    assert!(long_body(&l.model));
}

#[test]
fn a_looks_size_is_a_percentage_and_optional_in_files() {
    let old: Appearance = ron::from_str(r#"(model: "hero", body: "")"#).unwrap();
    assert_eq!((old.size, old.scale()), (0, 1.0));
    assert!(!ron::to_string(&old).unwrap().contains("size"));
    let big = Appearance { size: 115, ..old.clone() };
    assert!((big.scale() - 1.15).abs() < 1e-6);
    assert_eq!(ron::from_str::<Appearance>(&ron::to_string(&big).unwrap()).unwrap().size, 115);
    // Out of range sizes are kept sane.
    assert_eq!(Appearance { size: 5, ..old }.scale(), 0.25);
}

#[test]
fn a_feature_without_a_chosen_colour_takes_its_default() {
    use crate::defs::ColorFeature;
    let skin = ColorFeature { name: "skin".into(), shades: vec![[195, 152, 90]], colors: vec![], default: Some([194, 152, 120]), mask: String::new() };
    let hair = ColorFeature { name: "hair".into(), shades: vec![[249, 187, 47]], colors: vec![], default: None, mask: String::new() };
    let def = ModelDef { features: vec![skin, hair], ..ModelDef::new("m", "models/m.glb") };
    // No colours chosen: the skin takes its default, the hair stays as drawn.
    let none = Appearance::default();
    assert_eq!(feature_colors(&def, &none, None), vec![(&[[195u8, 152, 90]][..], [194, 152, 120])]);
    // A chosen colour wins over the default.
    let mut look = Appearance::default();
    look.colors.insert("skin".into(), [90, 58, 36]);
    look.colors.insert("hair".into(), [30, 22, 18]);
    assert_eq!(feature_colors(&def, &look, None), vec![(&[[195u8, 152, 90]][..], [90, 58, 36]), (&[[249u8, 187, 47]][..], [30, 22, 18])]);
    // Files without the field load (None), and None isn't written.
    let f: ColorFeature = ron::from_str(r#"(name: "skin", shades: [(1, 2, 3)])"#).unwrap();
    assert_eq!(f.default, None);
    assert!(!ron::to_string(&f).unwrap().contains("default"));
}

fn piece(id: &str, slot: &str, style: &str, fits: &[&str], hides: &[&str]) -> ModelDef {
    let part = crate::defs::ModelPart { slot: slot.into(), style: style.into(), fits: fits.iter().map(|s| s.to_string()).collect(), hides: hides.iter().map(|s| s.to_string()).collect(), offer: false, fitted: Vec::new() };
    ModelDef { part: Some(part), ..ModelDef::new(id, &format!("models/{id}.glb")) }
}

#[test]
fn a_figure_wears_its_bodys_pieces_then_its_choices_then_its_equipment() {
    let mut db = Database::default();
    db.models.push(ModelDef { parts: vec!["clothes_m".into(), "hair_short".into()], ..ModelDef::new("hero", "models/hero.glb") });
    db.models.push(ModelDef { parts: vec!["clothes_d".into()], ..ModelDef::new("dwarf", "models/dwarf.glb") });
    db.models.push(piece("clothes_m", "outfit", "clothes", &["hero"], &[]));
    db.models.push(piece("clothes_d", "outfit", "clothes", &["dwarf"], &[]));
    db.models.push(piece("plate_m", "outfit", "plate_armor", &["hero"], &[]));
    db.models.push(piece("plate_d", "outfit", "plate_armor", &["dwarf"], &[]));
    db.models.push(piece("hair_short", "hair", "hair_short", &["hero", "dwarf"], &[]));
    db.models.push(piece("hair_long", "hair", "hair_long", &["hero", "dwarf"], &[]));
    db.models.push(piece("helmet", "headwear", "helmet", &["hero", "dwarf"], &["hair"]));
    db.items.push(crate::defs::ItemDef { wear: "plate_armor".into(), ..crate::defs::ItemDef::fresh("plate") });
    db.items.push(crate::defs::ItemDef { wear: "helmet".into(), ..crate::defs::ItemDef::fresh("helm") });
    db.reindex();
    let (plain, none) = (Appearance { model: "hero".into(), ..Default::default() }, Gear::default());
    assert_eq!(parts_of(&db, "hero", &plain, &none), ["hair_short", "clothes_m"]);
    // A look's choice by style or by id replaces the body's piece; "-" takes it off.
    let mut look = plain.clone();
    look.parts.insert("hair".into(), "hair_long".into());
    assert_eq!(parts_of(&db, "hero", &look, &none), ["hair_long", "clothes_m"]);
    look.parts.insert("hair".into(), crate::defs::NO_PART.into());
    assert_eq!(parts_of(&db, "hero", &look, &none), ["clothes_m"]);
    // Worn armour shows as the body's own piece of the item's style; a helmet hides the hair.
    let armoured = Gear { worn: vec!["plate".into()], ..Default::default() };
    assert_eq!(parts_of(&db, "hero", &plain, &armoured), ["hair_short", "plate_m"]);
    assert_eq!(parts_of(&db, "dwarf", &Appearance { model: "dwarf".into(), ..Default::default() }, &armoured), ["plate_d"]);
    let helmed = Gear { worn: vec!["plate".into(), "helm".into()], ..Default::default() };
    assert_eq!(parts_of(&db, "hero", &plain, &helmed), ["helmet", "plate_m"]);
    // Another body's piece named by id: this body's piece of that style.
    let mut borrowed = Appearance { model: "dwarf".into(), ..Default::default() };
    borrowed.parts.insert("outfit".into(), "plate_m".into());
    assert_eq!(parts_of(&db, "dwarf", &borrowed, &none), ["plate_d"]);
    // A model without pieces and nothing worn: nothing to look up.
    assert!(parts_of(&db, "helmet", &plain, &none).is_empty());
}

#[test]
fn a_figure_on_furniture_wears_what_it_wears_standing_and_in_bed_its_clothes() {
    use crate::defs::{Armor, EquipSlot, ItemDef, ItemModel, Pose, Weapon};
    let mut db = Database::default();
    db.models.push(ModelDef { parts: vec!["clothes_m".into(), "hair_short".into()], ..ModelDef::new("hero", "models/hero.glb") });
    db.models.push(piece("clothes_m", "outfit", "clothes", &["hero"], &[]));
    db.models.push(piece("robe_m", "outfit", "robe", &["hero"], &[]));
    db.models.push(piece("plate_m", "outfit", "plate_armor", &["hero"], &[]));
    db.models.push(piece("hair_short", "hair", "hair_short", &["hero"], &[]));
    db.models.push(piece("hair_long", "hair", "hair_long", &["hero"], &[]));
    db.models.push(piece("cloak_m", "cloak", "cloak", &["hero"], &[]));
    db.models.push(piece("helmet_m", "headwear", "helmet", &["hero"], &["hair"]));
    let worn = |id: &str, wear: &str, slot: EquipSlot| ItemDef { wear: wear.into(), armor: Some(Armor::clothing(slot)), ..ItemDef::fresh(id) };
    db.items.push(worn("plate", "plate_armor", EquipSlot::Body));
    db.items.push(worn("cloak", "cloak", EquipSlot::Cloak));
    db.items.push(worn("helm", "helmet", EquipSlot::Head));
    db.items.push(worn("robe", "robe", EquipSlot::Clothing));
    let armed = |id: &str, long: bool| ItemDef { weapon: Some(Weapon { long, ..Weapon::melee("1d4") }), model: Some(ItemModel::new("models/w.glb")), ..ItemDef::fresh(id) };
    db.items.push(armed("sword", false));
    db.items.push(armed("spear", true));
    db.reindex();
    let mut look = Appearance { model: "hero".into(), ..Default::default() };
    look.parts.insert("hair".into(), "hair_long".into());
    let standing = Gear { weapon: Some("sword".into()), offhand: Some("spear".into()), back: Some("pack".into()), carrying: "crate".into(), ready: true, worn: vec!["plate".into(), "cloak".into()], lying: false, swing: None, melee: false };
    let shown = parts_of(&db, "hero", &look, &standing);
    assert_eq!(shown, ["cloak_m", "hair_long", "plate_m"]);
    // Sitting: the same pieces as standing (not the body's plain clothes).
    for pose in [Pose::Sit, Pose::Stand] {
        assert_eq!(parts_of(&db, "hero", &look, &standing.on_furniture(&db, pose)), shown, "{pose:?}");
    }
    // Seated: the sword at the hip and the backpack; nothing in the hands.
    let sit = standing.on_furniture(&db, Pose::Sit);
    assert_eq!((sit.weapon.as_deref(), sit.offhand.as_deref(), sit.back.as_deref(), sit.carrying.as_str(), sit.ready), (Some("sword"), None, Some("pack"), "", false));
    // In bed: no armour, cloak, helmet or weapon; the body's own clothes, the look's hair.
    let bed = standing.on_furniture(&db, Pose::Lie);
    assert_eq!(bed, Gear { lying: true, ..Gear::default() });
    assert_eq!(parts_of(&db, "hero", &look, &bed), ["hair_long", "clothes_m"]);
    // Clothes worn as an item stay on; armour chosen by the look comes off as worn armour does.
    let robed = Gear { worn: vec!["robe".into(), "plate".into(), "helm".into()], ..Gear::default() };
    assert_eq!(parts_of(&db, "hero", &look, &robed), ["helmet_m", "plate_m"]);
    assert_eq!(parts_of(&db, "hero", &look, &robed.on_furniture(&db, Pose::Lie)), ["hair_long", "robe_m"]);
    let mut guard = look.clone();
    guard.parts.insert("outfit".into(), "plate_armor".into());
    guard.parts.insert("headwear".into(), "helmet".into());
    assert_eq!(parts_of(&db, "hero", &guard, &Gear::default()), ["helmet_m", "plate_m"]);
    assert_eq!(parts_of(&db, "hero", &guard, &Gear::default().on_furniture(&db, Pose::Lie)), ["hair_long", "clothes_m"]);
}

/// A masked colour feature tints only the masked texels, each channel by the chosen colour over
/// the masked part's mean, so a texel twice as bright as the mean stays twice as bright; a piece
/// takes the body's default through its mask.
#[test]
fn a_masked_feature_tints_its_texels_and_keeps_their_shading() {
    // Two skin texels (mean 100 grey), one painted cloth texel left out by the mask.
    let mut px = vec![50, 50, 50, 255, 150, 150, 150, 255, 10, 200, 30, 255];
    let masks = [FeatureMask { name: "skin".into(), mask: vec![255, 255, 0].into(), mean: [100.0, 100.0, 100.0] }];
    tint_masked(&mut px, &masks, &[("skin", [200, 100, 50])]);
    assert_eq!(px, vec![100, 50, 25, 255, 255, 150, 75, 255, 10, 200, 30, 255]);
    // Half masked: halfway between the painted and the tinted colour.
    let mut half = vec![100, 100, 100, 255];
    tint_masked(&mut half, &[FeatureMask { name: "skin".into(), mask: vec![128].into(), mean: [100.0, 100.0, 100.0] }], &[("skin", [200, 100, 0])]);
    assert_eq!(half, vec![150, 100, 50, 255]);
    // Through the mask, not as shades; a piece takes the body's default first.
    let skin = |default| crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default, mask: "models/m_skin.png".into() };
    let body = ModelDef { features: vec![skin(Some([90, 58, 36]))], ..ModelDef::new("body", "models/body.glb") };
    let piece = ModelDef { features: vec![skin(None)], ..ModelDef::new("arms", "models/arms.glb") };
    let look = Appearance::default();
    assert!(feature_colors(&piece, &look, Some(&body)).is_empty());
    assert_eq!(masked_colors(&piece, &look, Some(&body)), vec![("skin", [90, 58, 36])]);
    assert!(masked_colors(&piece, &look, None).is_empty());
}

/// A texture made ready on the loading thread is the one a first drawing makes: the masked
/// colour features tinted too (else a look showed the art's colours where its texture was made
/// ahead and its own where it was made when drawn: a visitor wore other clothes than at home).
#[test]
fn a_texture_job_tints_the_masked_features_as_a_drawing_does() {
    let mut core = (*loaded().core).clone();
    let skin = crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default: Some([200, 100, 50]), mask: "models/m_skin.png".into() };
    core.def.features = vec![skin];
    core.texture = Some(std::sync::Arc::new(Image { bytes: vec![100, 100, 100, 255, 10, 200, 30, 255], width: 2, height: 1 }));
    core.masks = vec![FeatureMask { name: "skin".into(), mask: vec![255, 0].into(), mean: [100.0, 100.0, 100.0] }];
    let l = Loaded::of(std::sync::Arc::new(core));
    let job = texture_job(&l, &Appearance::default(), None, 1.0).expect("a job for the masked feature's colour");
    let made = job.make();
    assert_eq!(made.image.unwrap().bytes, vec![200, 100, 50, 255, 10, 200, 30, 255]);
}

/// The masks are read with the model: its mean over the masked texels; a mask that can't be
/// read is said by the model check, not an error.
#[test]
fn a_features_mask_is_read_with_the_model() {
    let img = Image { bytes: vec![200, 100, 50, 255, 0, 0, 0, 255], width: 2, height: 1 };
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 2, 1);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&[255, 255, 255, 255, 0, 0, 0, 255]).unwrap();
    }
    let f = |mask: &str| crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default: None, mask: mask.into() };
    let def = ModelDef { features: vec![f("models/mask.png"), f("models/gone.png")], ..ModelDef::new("m", "models/m.glb") };
    let (masks, notes) = feature_masks(&def, Some(&img), &|p: &str| if p == "models/mask.png" { Ok(png.clone()) } else { Err(std::io::Error::other("no such file")) });
    assert_eq!(masks.len(), 1);
    assert_eq!((masks[0].mask.to_vec(), masks[0].mean), (vec![255, 0], [200.0, 100.0, 50.0]));
    assert!(notes.len() == 1 && notes[0].contains("models/gone.png"), "{notes:?}");
    let (_, notes) = feature_masks(&def, None, &|_| Ok(png.clone()));
    assert!(notes[0].contains("no texture"));
}

/// A texture file is decoded once for every model that names it, and again once no one
/// holds it any more; other bytes are another picture.
#[test]
fn a_shared_texture_file_is_one_picture_for_all_its_models() {
    let file = |rgba: [u8; 8]| {
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, 2, 1);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&rgba).unwrap();
        }
        png
    };
    let (one, other) = (file([9, 8, 7, 255, 6, 5, 4, 255]), file([1, 2, 3, 255, 4, 5, 6, 255]));
    let a = shared_texture(&one).unwrap();
    let b = shared_texture(&one).unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b), "the same bytes are one picture");
    assert_eq!((a.width, a.height, a.bytes.clone()), (2, 1, vec![9, 8, 7, 255, 6, 5, 4, 255]));
    let c = shared_texture(&other).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&a, &c) && c.bytes[0] == 1, "other bytes are another picture");
    let held = std::sync::Arc::downgrade(&a);
    drop((a, b));
    assert!(held.upgrade().is_none(), "nothing keeps a picture no model holds");
    assert_eq!(shared_texture(&one).unwrap().bytes[0], 9);
    assert!(shared_texture(b"no picture").is_err());
}

/// A build's bone scale widens the flesh round its bone about the joint, in every pose, and
/// leaves the joints and the other bones' flesh where they were; a piece worn on the body is
/// skinned with the same and widens with it.
#[test]
fn a_bone_scale_widens_its_bones_flesh_and_the_pieces_on_it() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let plain = ModelDef::new("m", "models/m.glb");
    let built = ModelDef { bone_scales: vec![crate::defs::BoneScale { bone: "root".into(), width: 2.0, depth: 1.0 }], ..plain.clone() };
    let a = read_one(&plain, &[], &|_| Ok(glb.clone())).unwrap();
    let b = read_one(&built, &[], &|_| Ok(glb.clone())).unwrap();
    for clip in [None, a.model.clip("bend")] {
        let world = a.model.pose(clip, 0.3);
        assert_eq!(world, b.model.pose(clip, 0.3), "the joints stay");
        let (mut pa, mut pb) = (Vec::new(), Vec::new());
        a.model.skin(&a.skin_world(&world), &mut pa);
        b.model.skin(&b.skin_world(&world), &mut pb);
        // (Vertices 0 and 1 hang on the root, 2 on the upper bone.)
        let wide = |p: &[(Vec3, Vec3)]| (p[0].0 - p[1].0).length();
        assert!((wide(&pb) - 2.0 * wide(&pa)).abs() < 1e-4, "{} {}", wide(&pa), wide(&pb));
        assert!((pa[2].0 - pb[2].0).length() < 1e-5);
        // The same mesh worn as a piece on the built body.
        let mut on = Vec::new();
        a.model.skin_on(&b.skin_world(&world), &a.model.bind_to(&b.model), &mut on);
        assert!((wide(&on) - wide(&pb)).abs() < 1e-5);
    }
}

/// The grip lies past the wrist along the forearm, by default on its line; a model's own
/// [`ModelDef::grip`] moves it toward the palm, the side of the hand that faces the body.
#[test]
fn a_hand_grips_where_the_model_says_toward_the_palm() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut model = Model::load(&glb).unwrap();
    // (The two bones as a right forearm and hand, moved off the middle to x = 0.5.)
    for n in &mut model.nodes {
        n.name = match n.name.as_str() {
            "Root" => "RightForeArm".into(),
            "Upper" => "RightHand".into(),
            o => o.to_string(),
        };
    }
    let at = model.nodes.iter().position(|n| n.name == "RightForeArm").unwrap();
    model.nodes[at].t.x = 0.5;
    let def = ModelDef { stand: 2.0, ..ModelDef::new("m", "models/m.glb") };
    let core = core_of(&def, model.clone(), None);
    let hb = core.hands[0].expect("a right hand");
    let world = core.model.pose(None, 0.0);
    let (grip, axis, along) = hand_grip(&core, &hb, &world);
    let wrist = world[hb.node].w_axis.truncate();
    assert!((along - Vec3::Y).length() < 1e-5 && (axis - Vec3::Z).length() < 1e-5, "{along} {axis}");
    assert!((grip - (wrist + Vec3::Y * DEFAULT_GRIP[0] * 2.0)).length() < 1e-5);
    let core = core_of(&ModelDef { grip: Some([0.1, 0.05]), ..def }, model, None);
    let (grip, ..) = hand_grip(&core, &hb, &world);
    // (The palm faces the body's middle: toward -x for a hand right of it.)
    assert!((grip - (wrist + Vec3::Y * 0.2 - Vec3::X * 0.1)).length() < 1e-5, "{grip}");
}

#[test]
fn a_piece_takes_the_bodys_default_colour_before_its_own() {
    let skin = |default| crate::defs::ColorFeature { name: "skin".into(), shades: vec![[224, 172, 132]], colors: vec![], default, mask: String::new() };
    let orc = ModelDef { features: vec![skin(Some([125, 154, 98]))], ..ModelDef::new("orc", "models/orc.glb") };
    let clothes = ModelDef { features: vec![skin(None)], ..ModelDef::new("clothes", "models/clothes.glb") };
    let mut look = Appearance::default();
    assert!(feature_colors(&clothes, &look, None).is_empty());
    assert_eq!(feature_colors(&clothes, &look, Some(&orc)), vec![(&[[224u8, 172, 132]][..], [125, 154, 98])]);
    look.colors.insert("skin".into(), [90, 58, 36]);
    assert_eq!(feature_colors(&clothes, &look, Some(&orc)), vec![(&[[224u8, 172, 132]][..], [90, 58, 36])]);
}

#[test]
fn diagonal_walkers_turn_by_an_eighth() {
    // Facing right (the side wins at 45°) or down, walking down-right: halfway between.
    assert_eq!(diagonal_turn(Facing::Right, vec2(1.0, 1.0)), -1);
    assert_eq!(diagonal_turn(Facing::Down, vec2(1.0, 1.0)), 1);
    assert_eq!(compass(Facing::Right, -1), "se");
    assert_eq!(compass(Facing::Down, 1), "se");
    // Up-left, from both sides; straight lines and standing still don't turn.
    assert_eq!(compass(Facing::Up, diagonal_turn(Facing::Up, vec2(-1.0, -1.0))), "nw");
    assert_eq!(compass(Facing::Left, diagonal_turn(Facing::Left, vec2(-1.0, -1.0))), "nw");
    assert_eq!(diagonal_turn(Facing::Left, vec2(-1.0, 0.0)), 0);
    assert_eq!(diagonal_turn(Facing::Down, Vec2::ZERO), 0);
    // Walking backwards (facing up, moving down-left) keeps the facing.
    assert_eq!(diagonal_turn(Facing::Up, vec2(-1.0, 1.0)), 0);
    // Nearly straight: the nearest eighth is the facing itself.
    assert_eq!(diagonal_turn(Facing::Right, vec2(1.0, 0.2)), 0);
}

/// The pictures of poses stay under their memory: those asked for longest ago go, never
/// one asked for this frame.
#[test]
fn pictures_go_oldest_first_past_their_memory() {
    let key = |n: u32| PoseKey { model: "m".into(), colors: 0, gear: 0, parts: 0, anim: "idle".into(), frame: n, facing: 0, turn: 0, px: 32, detail: 0 };
    // A picture of 1024 x 1024 takes 4 MB.
    let cell = Cell { picture: None, rect: Rect::new(0.0, 0.0, 1024.0, 1024.0), base: Rect::default(), feet: Vec2::ZERO, head: None, tips: Vec::new(), hands: [Vec3::ZERO; 2], grips: [Vec2::ZERO; 2], chest: Vec3::ZERO, drawn: Rect::default(), px: PX, live: None, next: None, once: false };
    let mut c = Cache::default();
    let most = PICTURES_MB / 4;
    for n in 0..most as u32 {
        c.frame = n as u64;
        c.keep(key(n), cell.clone());
    }
    assert_eq!((c.poses.len(), c.dropped), (most, 0));
    c.frame = 1000;
    c.keep(key(1000), cell.clone());
    assert_eq!((c.poses.len(), c.dropped, c.bytes), (most, 1, most * 4 * 1024 * 1024));
    assert!(!c.poses.contains_key(&key(0)) && c.poses.contains_key(&key(1)) && c.poses.contains_key(&key(1000)));
    // Asked for this frame, all of them stay (for the moment).
    c.keep(key(1001), cell.clone());
    c.keep(key(1002), cell);
    assert!(c.poses.contains_key(&key(1000)) && c.poses.contains_key(&key(1002)));
    c.forget(|k| k.frame >= 1000);
    assert_eq!(c.bytes, c.poses.len() * 4 * 1024 * 1024);
}

#[test]
fn poses_step_through_their_clip() {
    let l = loaded();
    // 2 units tall, drawn 40 world px = 80 image px: 40 px per unit; the frame has room.
    assert_eq!(l.ppu, 40.0);
    assert!(l.frame.0 >= 88 && l.frame.1 >= 104 && l.frame.0.is_multiple_of(2));
    let look = Appearance { model: "m".into(), ..Default::default() };
    let gear = Gear::default();
    let req = |anim, time, once| PoseReq { look: &look, gear: &gear, anim, time, once, facing: Facing::Down, turn: 0, bust: false };
    // 1 s at 10 fps: 10 frames; looping time, one-shot fraction; unknown animations play
    // idle, else the first clip.
    assert_eq!(clip_frame(&l, &req("walk", 0.35, false)), (Some("bend".into()), 3, 0.3));
    assert_eq!(clip_frame(&l, &req("walk", 1.25, false)).1, 2);
    assert_eq!(clip_frame(&l, &req("walk", 0.999, true)).1, 9);
    assert_eq!(clip_frame(&l, &req("sit", 0.0, false)).0.as_deref(), Some("bend"));
    // No hands in this model: nothing to hold things with.
    assert!(l.hands.iter().all(Option::is_none));
}

/// A fall plays the `die` clip once from its first frame and then holds its last; a model
/// without a `die` clip has none to play (the runtime keeps the burst and the turned idle).
#[test]
fn a_fall_plays_the_die_clip_once_and_holds_its_last_frame() {
    use super::super::character::Anim;
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    let walk = ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None, as_made: false };
    db.models.push(ModelDef { clips: vec![walk.clone(), ClipMap { anim: "die".into(), ..walk.clone() }], ..ModelDef::new("dies", "models/m.glb") });
    db.models.push(ModelDef { clips: vec![walk], ..ModelDef::new("stands", "models/m.glb") });
    db.reindex();
    let models = Models::load(&db, &|_| Ok(glb.clone()));
    // The clip is 1 s at 10 frames a second.
    assert!(models.has_anim("dies", "die") && !models.has_anim("stands", "die"));
    assert_eq!(models.cycle_seconds("dies", "die"), Some(1.0));
    assert_eq!(models.cycle_seconds("stands", "die"), None);
    let l = models.get("dies").unwrap();
    let look = Appearance { model: "dies".into(), ..Default::default() };
    let gear = Gear::default();
    let frame = |anim: Anim| {
        let (name, time, once) = models.clip_req(&db, &look, &gear, anim, 123.0);
        assert_eq!((name.as_str(), once), ("die", true));
        clip_frame(l, &PoseReq { look: &look, gear: &gear, anim: &name, time, once, facing: Facing::Left, turn: 0, bust: false }).1
    };
    // Its first frame as it falls, then through it, its last frame from the end on (lying).
    assert_eq!([frame(Anim::Die(0)), frame(Anim::Die(500)), frame(Anim::Die(999)), frame(Anim::Die(1000))], [0, 5, 9, 9]);
}

#[test]
fn gear_takes_the_tool_in_use_instead_of_the_weapon() {
    use crate::inventory::ItemStack;
    let eq = crate::state::Equipment { weapon: Some(ItemStack::new("sword", 1)), offhand: Some(ItemStack::new("shield", 1)), ..Default::default() };
    let g = Gear::of(&eq, "", Some("rod"));
    assert_eq!((g.weapon.as_deref(), g.offhand.as_deref()), (Some("rod"), Some("shield")));
    assert_eq!(Gear::of(&eq, "crate", None).carrying, "crate");
    assert_eq!(g.equipment().item(crate::defs::EquipSlot::Weapon), Some("rod"));
}

#[test]
fn a_short_weapon_hangs_at_the_hip_a_long_one_stays_in_the_hands() {
    use crate::defs::{ItemDef, ItemModel, Weapon};
    let mut db = Database::default();
    let with = |id: &str, w: Weapon| ItemDef { weapon: Some(w), model: Some(ItemModel::new("models/x.glb")), ..ItemDef::fresh(id) };
    db.items.push(with("sword", Weapon::melee("1d6")));
    // The SRD's spear: versatile, not two-handed, but long.
    db.items.push(with("spear", Weapon { long: true, ..Weapon::melee("1d6") }));
    let gear = |id: &str| Gear { weapon: Some(id.into()), ..Default::default() };
    assert_eq!(sheathed(&db, &gear("sword"), "idle"), Some("sword"));
    assert_eq!(sheathed(&db, &gear("sword"), "attack_1h"), None, "attacking: in the hand");
    assert_eq!(sheathed(&db, &gear("spear"), "idle"), None);
    // A greatsword: neither at the hip nor in the hand, across the back; drawn in a fight. A glaive stays in the hands.
    let two = |long| Weapon { long, properties: vec![crate::defs::WeaponProperty::TwoHanded], ..Weapon::melee("2d6") };
    db.items.push(with("greatsword", two(false)));
    db.items.push(with("glaive", two(true)));
    assert_eq!((sheathed(&db, &gear("greatsword"), "idle"), slung(&db, &gear("greatsword"), "walk")), (None, Some("greatsword")));
    assert_eq!(slung(&db, &gear("greatsword"), "attack_2h"), None, "attacking: in the hands");
    assert_eq!(slung(&db, &Gear { ready: true, ..gear("greatsword") }, "idle"), None, "in a fight: in the hands");
    assert_eq!((slung(&db, &gear("glaive"), "idle"), slung(&db, &gear("sword"), "idle")), (None, None));
}

/// A `.glb` of a square one unit across standing up, mapped over its whole texture (a still
/// model whose texels per unit are its picture's side).
fn quad_glb() -> Vec<u8> {
    let (mut bin, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for (x, y) in [(-0.5f32, 0.0f32), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)] {
        bin.extend([x, y, 0.0].iter().flat_map(|f| f.to_le_bytes()));
        normals.extend([0.0f32, 0.0, 1.0].iter().flat_map(|f| f.to_le_bytes()));
        uvs.extend([x + 0.5, 1.0 - y].iter().flat_map(|f| f.to_le_bytes()));
    }
    let indices: Vec<u8> = [0u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()).collect();
    let (np, nn, nu, ni) = (bin.len(), normals.len(), uvs.len(), indices.len());
    bin.extend(normals);
    bin.extend(uvs);
    bin.extend(indices);
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],"textures":[{{"source":0}}],"images":[{{"uri":"none.png"}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{np}}},{{"buffer":0,"byteOffset":{np},"byteLength":{nn}}},{{"buffer":0,"byteOffset":{},"byteLength":{nu}}},{{"buffer":0,"byteOffset":{},"byteLength":{ni}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-0.5,0,0],"max":[0.5,1,0]}},{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},{{"bufferView":3,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#,
        bin.len(),
        np + nn,
        np + nn + nu
    )
    .into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
    glb.extend((json.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bin);
    glb
}

/// A finer texture detail reaches a texture whose picture was let go of: the model reads it
/// again from its file beside the frame (its loader's work), the coarse texture drawn meanwhile;
/// then the texture is the whole picture's first level (read back from the card), the coarse one
/// is gone, and a coarser detail again makes the whole picture's level once more. Skipped
/// without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
#[test]
fn a_finer_detail_reads_a_picture_let_go_of_again() {
    use super::super::detail::Plan;
    use crate::settings::TextureDetail;
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let (m, whole, reads) = let_go_fixture();
        let side = whole.width as u32;
        let levels = Levels::of(&whole, None, 0);
        let settle = |m: &Models, plan: Plan| {
            for _ in 0..2000 {
                m.follow_plan(plan);
                if applied() == plan && !m.remaking() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("never took {plan:?}");
        };
        // Coarse: the texture leaves out the top levels, its picture goes.
        let coarse = Plan::of(TextureDetail::Quarter, 1.0);
        settle(&m, coarse);
        let l = m.get("plain").unwrap();
        let skip = l.skip_at(coarse, 1.0);
        assert!(l.texels > 0.0 && skip >= 1, "the fixture leaves something out: texels {} skip {skip}", l.texels);
        let t = m.still_texture("plain").expect("its texture");
        assert_eq!((t.width() as u32, t.get_texture_data().bytes), (side >> skip, levels.colour[skip as usize - 1].bytes.clone()));
        assert!(m.texture_image("plain").is_none(), "its picture was let go of");
        let read_before = reads.load(std::sync::atomic::Ordering::Relaxed);
        // Finer: read again beside the frame, the coarse texture drawn until then.
        m.follow_plan(Plan::FULL);
        if m.remaking() {
            assert_eq!(texture_for(l, &Appearance { model: "plain".into(), ..Default::default() }, None, 1.0), Some(t.clone()), "meanwhile the coarse one");
        }
        settle(&m, Plan::FULL);
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), read_before + 1, "read again once");
        let fine = m.still_texture_now("plain").expect("the finer texture");
        assert_eq!((fine.width() as u32, fine.levels()), (side, levels.colour.len() as u32 + 1));
        assert!(fine.get_texture_data().bytes == whole.bytes, "the whole picture's first level");
        assert_eq!(l.textures.borrow().len(), 1, "the coarse texture went");
        assert!(m.texture_image("plain").is_none(), "and its picture again");
        // Coarse again: the whole picture's level once more, the fine one gone.
        settle(&m, coarse);
        let again = m.still_texture_now("plain").expect("the coarse texture");
        assert_eq!(again.get_texture_data().bytes, levels.colour[skip as usize - 1].bytes);
        assert_eq!(l.textures.borrow().len(), 1);
    });
    done.join().unwrap();
}

/// A game's models of one model `plain` whose picture (512 px, with detail in every level) is let
/// go of once its texture is made, the picture as its texture's first level is (bled), and how
/// often the picture was read.
fn let_go_fixture() -> (Models, Image, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let glb = quad_glb();
    let side = 512u32;
    let mut px = Vec::with_capacity((side * side * 4) as usize);
    for k in 0..side * side {
        let h = k.wrapping_mul(2654435761);
        px.extend_from_slice(&[(h >> 24) as u8, (h >> 16) as u8, 59, 255]);
    }
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, side, side);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = reads.clone();
    let mut db = Database::default();
    db.models.push(ModelDef { texture: "t/detail.png".into(), ..ModelDef::new("plain", "models/plain.glb") });
    db.reindex();
    let read: Reader = std::sync::Arc::new(move |p: &str| {
        if p == "t/detail.png" {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(png.clone());
        }
        Ok(glb.clone())
    });
    let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[Need::Model("plain".into())]);
    let mut whole = Image { bytes: px, width: side as u16, height: side as u16 };
    whole.bleed(4);
    (m, whole, reads)
}

/// A close view (the dialog's bust) of a model that let go of its picture draws the map's coarse
/// texture and asks for the whole one: the picture is read again beside the frame, the whole
/// texture kept beside the coarse one while a close view shows the model, and let go of
/// [`CLOSE_KEEP_FRAMES`] after the last (the coarse one stays). Skipped without a graphics
/// adapter, unless `RUSTPG_GPU_TESTS=1`.
#[test]
fn a_close_view_reads_a_picture_let_go_of_again() {
    use super::super::detail::Plan;
    use crate::settings::TextureDetail;
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let (m, whole, reads) = let_go_fixture();
        let coarse = Plan::of(TextureDetail::Quarter, 1.0);
        for _ in 0..2000 {
            m.follow_plan(coarse);
            if applied() == coarse && !m.remaking() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let l = m.get("plain").unwrap();
        let look = Appearance { model: "plain".into(), ..Default::default() };
        let t = texture_for(l, &look, None, 1.0).expect("the map's texture");
        assert!(t.width() < whole.width as f32 && m.texture_image("plain").is_none(), "coarse, its picture let go of");
        let read_before = reads.load(std::sync::atomic::Ordering::Relaxed);
        // The close view: the coarse texture now, the whole one asked for.
        m.set_close(true);
        assert_eq!(texture_for(l, &look, None, 1.0), Some(t.clone()), "meanwhile the coarse one");
        m.set_close(false);
        let next_frame = || {
            m.cache.borrow_mut().frame += 1;
            m.close_textures();
            m.let_go_of_close_rereads();
        };
        let whole_key = keyed(base_key(&l.def, &look, None), 0);
        for _ in 0..2000 {
            next_frame();
            if l.textures.borrow().contains_key(&whole_key) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), read_before + 1, "read again once");
        let fine = l.textures.borrow().get(&whole_key).cloned().expect("the whole texture");
        assert!(fine.width() as u16 == whole.width && fine.get_texture_data().bytes == whole.bytes, "the whole picture's first level");
        assert_eq!(l.textures.borrow().len(), 2, "beside the map's");
        m.set_close(true);
        assert_eq!(texture_for(l, &look, None, 1.0), Some(fine.clone()), "the close view's now");
        m.set_close(false);
        assert_eq!(texture_for(l, &look, None, 1.0), Some(t.clone()), "the map's as before");
        // No close view shows it: it goes, the map's stays.
        for _ in 0..=CLOSE_KEEP_FRAMES + 1 {
            next_frame();
        }
        assert!(!l.textures.borrow().contains_key(&whole_key) && l.textures.borrow().len() == 1, "the whole one went");
        assert_eq!(texture_for(l, &look, None, 1.0), Some(t), "the map's stays");
        assert!(m.texture_image("plain").is_none(), "nothing held of the picture");
    });
    done.join().unwrap();
}

/// A texture made with top levels left out is the whole one's levels below them: its first
/// level the picture halved as often (the same box filter as the whole texture's levels), the
/// glow alike, as many levels after it as the whole one has there.
#[test]
fn a_texture_with_less_detail_is_the_whole_ones_levels() {
    let mut img = Image::gen_image_color(256, 128, Color::new(0.0, 0.0, 0.0, 1.0));
    for (k, px) in img.bytes.chunks_mut(4).enumerate() {
        let k = (k as u32).wrapping_mul(2654435761);
        px.copy_from_slice(&[(k >> 24) as u8, (k >> 16) as u8, (k >> 8) as u8, 255]);
    }
    let glow = img.half();
    let whole = Levels::of(&img, Some(&glow), 0);
    assert!(whole.first.is_none() && whole.colour.len() == 5);
    for skip in 1..=3usize {
        let less = Levels::of(&img, Some(&glow), skip as u32);
        let (first, g) = less.first.as_ref().expect("its own first level");
        assert_eq!(first.bytes, whole.colour[skip - 1].bytes, "{skip}: its first level");
        assert_eq!(g.as_ref().unwrap().bytes, whole.glow[skip - 1].bytes, "{skip}: the glow's");
        assert!(less.colour.iter().zip(&whole.colour[skip..]).all(|(a, b)| a.bytes == b.bytes) && less.colour.len() == 5 - skip);
        assert!(less.bytes() < whole.bytes() + img.bytes.len());
    }
    // Never all of them: the last level stays.
    assert_eq!(Levels::of(&img, None, 9).colour.len(), 0);
}

/// A texture in a look's colours with top levels left out is recoloured first and reduced after:
/// its levels are those of the whole recoloured picture (not the art's colours reduced and then
/// recoloured, which would miss the shades the box filter blends).
#[test]
fn a_recoloured_texture_with_less_detail_is_the_recoloured_ones_levels() {
    let hair = [[120u8, 60, 20], [90, 40, 10]];
    let mut img = Image::gen_image_color(256, 256, Color::new(0.0, 0.0, 0.0, 1.0));
    for (k, px) in img.bytes.chunks_mut(4).enumerate() {
        let c = if (k / 7) % 3 == 0 { hair[k % 2] } else { [(k % 251) as u8, (k / 256 % 253) as u8, 77] };
        px.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    let red = [200u8, 10, 10];
    let mut recoloured = img.clone();
    crate::render::recolor::recolor(&mut recoloured.bytes, &[(&hair[..], red)]);
    assert!(recoloured.bytes != img.bytes);
    recoloured.bleed(4);
    let whole = Levels::of(&recoloured, None, 0);
    for skip in 1..=2u32 {
        let job = TextureJob { target: TextureTarget::Model("m".into(), 0), image: Some(img.clone()), glow: None, features: vec![(hair.to_vec(), red)], tints: Vec::new(), skip, recipe: None };
        let made = job.make();
        let levels = made.levels.expect("its levels");
        let (first, _) = levels.first.as_ref().expect("its own first level");
        assert_eq!(first.bytes, whole.colour[skip as usize - 1].bytes, "{skip}: the recoloured picture halved");
        assert!(levels.colour.iter().zip(&whole.colour[skip as usize..]).all(|(a, b)| a.bytes == b.bytes));
    }
}

/// A model's texels per model unit, from its mesh: a square of 2 x 2 units mapped over a whole
/// 64 px texture shows 32 texels a unit; triangles mapped to a point (a palette's colour) are
/// left out; a quarter of the surface magnified (the lower tenth by area) decides.
#[test]
fn a_models_texel_density_is_measured_from_its_mesh() {
    let v = |x: f32, y: f32, u: f32, w: f32| crate::model::SkinVertex { pos: Vec3::new(x, y, 0.0), normal: Vec3::Z, uv: vec2(u, w), joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: [255; 4] };
    let square = vec![v(0.0, 0.0, 0.0, 0.0), v(2.0, 0.0, 1.0, 0.0), v(2.0, 2.0, 1.0, 1.0), v(0.0, 2.0, 0.0, 1.0)];
    let m = Model::still(square.clone(), vec![0, 1, 2, 0, 2, 3], None);
    assert!((texel_density(&m, 64.0, 64.0) - 32.0).abs() < 1e-3);
    // A palette strip's point: nothing to measure.
    let point = vec![v(0.0, 0.0, 0.5, 0.5), v(2.0, 0.0, 0.5, 0.5), v(2.0, 2.0, 0.5, 0.5)];
    assert_eq!(texel_density(&Model::still(point, vec![0, 1, 2], None), 64.0, 64.0), 0.0);
    // Beside it a square as large showing only a quarter of the texture across (8 texels a unit).
    let mut both = square;
    both.extend([v(4.0, 0.0, 0.0, 0.0), v(6.0, 0.0, 0.25, 0.0), v(6.0, 2.0, 0.25, 0.25), v(4.0, 2.0, 0.0, 0.25)]);
    let m = Model::still(both, vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7], None);
    assert!((texel_density(&m, 64.0, 64.0) - 8.0).abs() < 1e-3);
}

/// The free camera: at rest it is the game's own (the world's south and east along the ground's
/// diamonds, 30 degrees from above); turned, the front goes to the right; straight from above
/// works; what it looks at stays in the middle and zoom 2 is twice as large.
#[test]
fn the_orbit_camera_starts_as_the_games_and_goes_round_the_model() {
    let near = |a: Vec2, b: Vec2| (a - b).length() < 1e-4;
    let middle = vec3(0.0, 1.0, 0.0);
    // A picture of 230 x 230 pixels of a sphere of radius 1: 100 pixels a unit.
    let pose = ClipPose { joints: Vec::new(), middle, radius: 1.0, facing: 0.0, parts: Vec::new(), scale: 1.0, stand: 2.0, near: true };
    let at = |o: Orbit, p: Vec3| pose.to_picture(&o, vec2(230.0, 230.0))(p) - vec2(115.0, 115.0);
    let game = Orbit::default();
    assert_eq!((game.yaw, game.elevation, game.zoom), (-45.0, 30.0, 1.0));
    let d = std::f32::consts::FRAC_1_SQRT_2 * 100.0;
    assert!(near(at(game, middle), Vec2::ZERO));
    assert!(near(at(game, middle + Vec3::Z), vec2(-d, d / 2.0)), "its front (south) down and to the left, 2:1: {}", at(game, middle + Vec3::Z));
    assert!(near(at(game, middle + Vec3::X), vec2(d, d / 2.0)), "east down and to the right");
    assert!(near(at(game, middle + Vec3::Y), vec2(0.0, -100.0 * 30f32.to_radians().cos())));
    // From its left side (the front to the right), level.
    let side = Orbit { yaw: 90.0, elevation: 0.0, zoom: 1.0, pan: Vec3::ZERO };
    assert!(near(at(side, middle + Vec3::Z), vec2(100.0, 0.0)) && near(at(side, middle + Vec3::Y), vec2(0.0, -100.0)));
    // Back from the picture: the place under a pixel, as deep as the one it was dragged from, however the view stands.
    for o in [game, side, Orbit { yaw: 130.0, elevation: -35.0, zoom: 1.7, pan: vec3(0.2, -0.1, 0.4) }] {
        let (from, size) = (middle + vec3(0.3, -0.4, 0.5), vec2(230.0, 230.0));
        let to = o.under(middle, 1.0, size, at(o, from) + vec2(115.0 + 12.0, 115.0 - 30.0), from);
        assert!(near(at(o, to), at(o, from) + vec2(12.0, -30.0)) && (to - from).dot(o.to_viewer()).abs() < 1e-4, "{to}");
    }
    // Straight from above, twice as large: the front down, the height gone.
    let above = Orbit { yaw: 0.0, elevation: 90.0, zoom: 2.0, pan: Vec3::ZERO };
    assert!(near(at(above, middle + Vec3::Z), vec2(0.0, 200.0)) && near(at(above, middle + Vec3::Y), Vec2::ZERO));
    // Moved by a drag the picture goes with the pointer, whatever the zoom; a place centred stays there as the view turns.
    let mut moved = Orbit { yaw: 30.0, elevation: 50.0, zoom: 2.0, pan: Vec3::ZERO };
    let was = at(moved, middle + Vec3::Y);
    moved.pan_by(vec2(12.0, -30.0), vec2(230.0, 230.0));
    assert!(near(at(moved, middle + Vec3::Y) - was, vec2(12.0, -30.0)));
    moved.pan_to(vec2(0.5, 0.25));
    assert!(moved.panned().abs_diff_eq(vec2(0.5, 0.25), 1e-5) && near(at(moved, middle), vec2(-100.0, 50.0)));
    pose.centre(&mut moved, middle + Vec3::X * 0.5);
    for yaw in [30.0, 200.0] {
        moved.yaw = yaw;
        assert!(near(at(moved, middle + Vec3::X * 0.5), Vec2::ZERO));
    }
    // A wide picture shows the sphere whole too, and the nearer point is nearer in depth.
    let m = side.matrix(middle, 1.0, vec2(460.0, 230.0));
    assert!((m.project_point3(middle + Vec3::Y).y - 1.0 / 1.15).abs() < 1e-5 && (m.project_point3(middle + Vec3::Z).x - 0.5 / 1.15).abs() < 1e-5);
    assert!(m.project_point3(middle - Vec3::X).z < m.project_point3(middle + Vec3::X).z, "its right side is the near one");
}

/// A clip posed by its name and by value gives the joints' places: the fixture's `bend` turns the
/// upper bone a quarter about Z in one second, the root's move sideways taken out.
#[test]
fn a_clip_by_name_or_by_value_poses_the_joints() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    db.models.push(ModelDef::new("m", "models/m.glb"));
    db.reindex();
    let m = Models::load(&db, &|_| Ok(glb.clone()));
    let look = Appearance { model: "m".into(), ..Default::default() };
    let pose = |clip: ClipOf, t: f32| m.clip_pose(&db, &look, clip, t).expect("a pose").joints;
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-3;
    for clip in [ClipOf::Rest, ClipOf::Named("bend")] {
        let j = pose(clip, 0.0);
        assert_eq!(j.iter().map(|j| (j.name.as_str(), j.parent)).collect::<Vec<_>>(), [("Root", None), ("Upper", Some(0))]);
        assert!(near(j[0].at(), Vec3::ZERO) && near(j[1].at(), Vec3::Y), "{j:?}");
        assert!(near(j[1].place.transform_vector3(Vec3::X), Vec3::X), "unturned at the start");
    }
    // Past its end: its last moment, not its start again; the root's two units sideways left out.
    for t in [1.0, 7.0] {
        let j = pose(ClipOf::Named("bend"), t);
        assert!(near(j[0].at(), Vec3::ZERO) && near(j[1].at(), Vec3::Y), "{j:?}");
        assert!(near(j[1].place.transform_vector3(Vec3::X), Vec3::Y), "a quarter turn about Z: {j:?}");
    }
    // A clip no file holds: the upper bone lifted by one.
    let own = crate::model::Clip { name: "own".into(), duration: 1.0, tracks: vec![crate::model::Track { node: m.get("m").unwrap().model.node("Upper").unwrap(), path: crate::model::Path::Translation, step: false, times: vec![0.0, 1.0], values: vec![[0.0, 1.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0]] }] };
    assert!(near(pose(ClipOf::Given(&own), 0.5)[1].at(), Vec3::Y * 1.5));
    assert!(m.clip_pose(&db, &look, ClipOf::Named("own"), 0.0).is_none(), "its files have no such clip");
}

/// What is drawn over a clip's picture lies on it: the meshes' bones are the joints' places also
/// where a clip is turned to face the front, and the picture's pixels are where
/// [`ClipPose::to_picture`] puts the mesh, from any side. Skipped without a graphics adapter, unless
/// `RUSTPG_GPU_TESTS=1`.
#[test]
fn a_clips_picture_and_its_joints_agree() {
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        db.models.push(ModelDef::new("m", "models/m.glb"));
        db.reindex();
        let m = Models::load(&db, &|_| Ok(glb.clone()));
        let l = m.get("m").unwrap();
        let look = Appearance { model: "m".into(), ..Default::default() };
        let gear = Gear::default();
        let req = PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.5, once: true, facing: Facing::Down, turn: 0, bust: false };
        let bend = l.model.clip("bend");
        let mut p = posed_in(l, &[], None, &|_| None, &db, &req, (bend, 0.7), 0.5, true);
        p.turn_by(-ISO_TURN);
        for ((j, bone), ib) in posed_joints(l, bend, 0.7, 0.5).iter().zip(&p.parts[0].bones).zip(&l.model.inverse_bind) {
            assert!((j.place * *ib).abs_diff_eq(*bone, 1e-4), "{}", j.name);
        }
        let (w, h) = (200u32, 160u32);
        for (yaw, elevation, zoom, time, pan) in [
            (0.0, 0.0, 1.0, 0.0, [0.0, 0.0]),
            (-45.0, 30.0, 1.0, 0.0, [0.0, 0.0]),
            (30.0, -20.0, 1.3, 0.5, [0.0, 0.0]),
            (200.0, 60.0, 0.7, 0.9, [0.0, 0.0]),
            (30.0, 20.0, 0.5, 0.5, [0.6, -0.5]),
            (200.0, 60.0, 0.5, 0.9, [-0.7, 0.4]),
        ] {
            let mut view = Orbit { yaw, elevation, zoom, pan: Vec3::ZERO };
            view.pan_to(pan.into());
            let pose = m.clip_pose(&db, &look, ClipOf::Named("bend"), time).unwrap();
            let to = pose.to_picture(&view, vec2(w as f32, h as f32));
            let mut points = Vec::new();
            l.model.skin(&l.model.pose(bend, time), &mut points);
            let (lo, hi) = points.iter().map(|(p, _)| to(*p)).fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
            let image = m.clip_picture(&pose, &view, w, h).expect("a picture").get_texture_data();
            // (Smoothed by its size: twice as large.)
            let k = image.width as f32 / w as f32;
            let (mut a, mut b) = (Vec2::MAX, Vec2::MIN);
            for y in 0..image.height as u32 {
                for x in 0..image.width as u32 {
                    if image.get_pixel(x, y).a > 0.5 {
                        (a, b) = (a.min(vec2(x as f32, y as f32) / k), b.max(vec2(x as f32 + 1.0, y as f32 + 1.0) / k));
                    }
                }
            }
            // (A corner's last pixel may be covered by less than half.)
            assert!((a - lo).abs().max_element() < 4.0 && (b - hi).abs().max_element() < 4.0, "{view:?}: drawn {a} to {b}, said {lo} to {hi}");
        }
    });
    done.join().unwrap();
}

/// A person's clip out of a library is turned as a whole to face the front; one an animation keeps as made is not, there and where it
/// is shown by its name. The other animations of the same model keep their turn.
#[test]
fn a_clip_kept_as_made_is_not_turned() {
    let read = |f: &str| std::fs::read(format!("{}/../../assets/starter_library/{f}", env!("CARGO_MANIFEST_DIR")));
    let mut db = Database::default();
    let map = |anim: &str, clip: &str| ClipMap { anim: anim.into(), clip: clip.into(), fps: 8.0, hit: None, as_made: false };
    let def = ModelDef { clip_files: vec!["models/human_m_clips.glb".into()], clips: vec![map("idle", "Hit_Reaction")], ..ModelDef::new("man", "models/human_m.glb") };
    db.models.push(def.clone());
    db.reindex();
    let mut m = Models::load(&db, &|f| read(f));
    let turn = |m: &Models, anim: &str| turn_of(m.get("man").unwrap(), anim, Some("Hit_Reaction"));
    let usual = turn(&m, "idle");
    assert!(usual.to_degrees().abs() > 20.0, "a clip with a turn: {}", usual.to_degrees());
    assert_eq!((turn(&m, "hurt"), m.clip_turn("man", "Hit_Reaction")), (usual, usual), "what it lacks is its idle");
    let head = |m: &Models, clip: ClipOf| m.clip_pose(&db, &Appearance { model: "man".into(), ..Default::default() }, clip, 0.0).unwrap().joints.iter().find(|j| j.name == "LeftHand").unwrap().at();
    let (named, made) = (head(&m, ClipOf::Named("Hit_Reaction")), head(&m, ClipOf::Made("Hit_Reaction")));
    assert!((Mat4::from_rotation_y(usual).transform_point3(made) - named).length() < 1e-4 && (made - named).length() > 1e-3);
    let mut kept = def;
    kept.clips[0].as_made = true;
    assert!(m.set_def(&kept));
    assert_eq!((turn(&m, "idle"), turn(&m, "hurt"), m.clip_turn("man", "Hit_Reaction")), (0.0, 0.0, 0.0));
    assert!((head(&m, ClipOf::Named("Hit_Reaction")) - made).length() < 1e-6);
    // Another animation that plays another clip has its own turn still.
    kept.clips.push(map("walk", "Walking"));
    assert!(m.set_def(&kept));
    let l = m.get("man").unwrap();
    assert_eq!(turn_of(l, "walk", Some("Walking")), l.align.get("Walking").copied().unwrap_or(0.0));
}

/// The starter library's model `id` with its pieces, and its spear.
fn library_figure(id: &str) -> (Models, Database) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library");
    let mut db = crate::project::Project::load(&root).unwrap().db;
    db.models.retain(|m| m.id == id || m.part.as_ref().is_some_and(|p| p.fits.iter().any(|f| f == id)));
    db.items.retain(|i| i.id == "spear");
    db.reindex();
    let m = Models::load(&db, &|f: &str| std::fs::read(root.join(f)));
    (m, db)
}

/// A clip shown by its name has what the figure holds in its hands, inside the sphere looked at; and in a contact sheet a shaft thinner
/// than a pixel is whole from its head down to the figure, however upright it stands. Skipped without a graphics adapter, unless
/// `RUSTPG_GPU_TESTS=1`.
#[test]
fn a_held_spear_is_drawn_in_a_clip_and_whole_in_a_sheet() {
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let (m, db) = library_figure("halfling");
        let look = Appearance { model: "halfling".into(), ..Default::default() };
        let spear = Gear { weapon: Some("spear".into()), ready: true, ..Default::default() };
        let clip = m.get("halfling").unwrap().def.clip_of("rest_spear").unwrap().clip.clone();
        let (bare, held) = (m.clip_pose(&db, &look, ClipOf::Named(&clip), 0.0).unwrap(), m.clip_pose_with(&db, &look, &spear, ClipOf::Named(&clip), 0.0).unwrap());
        assert!(held.parts.len() > bare.parts.len() && held.radius > bare.radius, "{} parts, {} without the spear", held.parts.len(), bare.parts.len());
        assert_eq!(m.clip_pose_with(&db, &look, &spear, ClipOf::Named(&clip), 2.0).unwrap().radius, held.radius, "the picture stays still");
        // (From the left the spear stands behind the figure, upright: its head over the figure's.)
        let ground = Color::from_rgba(74, 112, 60, 255);
        let sheet = |gear: &Gear| m.sheet(&db, &look, gear, &["rest_spear".into()], &[Facing::Left], 1, ground).unwrap().0;
        let (with, without) = (sheet(&spear), sheet(&Gear::default()));
        let differs = |y: u32| (0..with.width as u32).any(|x| with.get_pixel(x, y) != without.get_pixel(x, y));
        let rows = |image: &Image| (0..image.height as u32).find(|y| (0..image.width as u32).any(|x| image.get_pixel(x, *y) != ground)).unwrap();
        let (tip, head) = (rows(&with), rows(&without));
        assert!(tip + 5 < head, "its point is above the figure: {tip}, {head}");
        for y in tip..head {
            assert!(differs(y), "a gap in the shaft in row {y} of {tip} to {head}");
        }
    });
    done.join().unwrap();
}

/// The check asks a figure for hands and the four animations, and what is none for neither.
#[test]
fn only_a_figure_is_asked_for_animations() {
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    let clips = vec![ClipMap { anim: "open".into(), clip: "gone".into(), fps: 8.0, hit: None, as_made: false }, ClipMap { anim: "idle".into(), clip: "gone".into(), fps: 8.0, hit: None, as_made: false }];
    db.models.push(ModelDef { clips, ..ModelDef::new("m", "models/m.glb") });
    db.reindex();
    let m = Models::load(&db, &|_| Ok(glb.clone()));
    let (figure, thing) = (m.check(&db, "m", true).unwrap(), m.check(&db, "m", false).unwrap());
    let has = |lines: &[String], s: &str| lines.iter().any(|l| l.contains(s));
    assert!(has(&figure, "a figure ") && has(&figure, "hands: none") && has(&figure, "! no clip for the animation walk"), "{figure:?}");
    assert!(has(&thing, "no figure, ") && !has(&thing, "hands") && !has(&thing, "no clip for"), "{thing:?}");
    assert!(has(&thing, "! the animation idle plays the clip gone"), "a mapped clip that is missing is wrong for both: {thing:?}");
}

/// A piece's fit is applied where it lies at rest, in its bone's space: moved by parts of the body's height along the bone's axes, turned and sized
/// about its joint, and the bone carries all of it through a clip; without one there is nothing to apply. An edited fit is taken without a file read.
#[test]
fn a_fit_moves_a_piece_in_its_bones_space_and_the_bone_carries_it() {
    use crate::defs::PartFit;
    let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
    let mut db = Database::default();
    db.models.push(ModelDef::new("body", "models/m.glb"));
    db.models.push(ModelDef { stand: 5.0, ..ModelDef::new("other", "models/m.glb") });
    db.models.push(ModelDef { part: Some(crate::defs::ModelPart { slot: "hat".into(), fits: vec!["body".into(), "other".into()], ..Default::default() }), ..ModelDef::new("hat", "models/m.glb") });
    db.reindex();
    let mut m = Models::load(&db, &|_| Ok(glb.clone()));
    assert!(fit_of(m.get("hat").unwrap(), m.get("body").unwrap()).is_none(), "as built: nothing is applied");
    let fitted = |m: &mut Models, fits: &[PartFit]| {
        let mut d = db.model("hat").unwrap().clone();
        d.part.as_mut().unwrap().fitted = fits.to_vec();
        assert!(m.set_def(&d), "taken as it is");
    };
    // The piece's points in the body's pose, and the upper bone's joint there.
    let points = |m: &Models, body: &str, clip: Option<&str>| -> (Vec<Vec3>, Mat4) {
        let (p, l) = (m.get("hat").unwrap(), m.get(body).unwrap());
        let world = l.model.pose(clip.and_then(|c| l.model.clip(c)), 0.5);
        let f = fit_of(p, l).map_or(Mat4::IDENTITY, |f| f.0);
        let bones: Vec<Mat4> = p.model.bind_to(&l.model).iter().zip(&p.model.inverse_bind).map(|(b, ib)| world[b.unwrap()] * *ib * f).collect();
        let mut out = Vec::new();
        p.model.skin_mats(&bones, &mut out);
        (out.into_iter().map(|p| p.0).collect(), world[l.model.node("Upper").unwrap()])
    };
    let (rest, bent) = (points(&m, "body", None), points(&m, "body", Some("bend")));
    let on_upper = |d: &Models| d.get("hat").unwrap().model.vertices.iter().position(|v| v.weights[0] > 0.99 && d.get("hat").unwrap().model.nodes[d.get("hat").unwrap().model.joints[v.joints[0] as usize]].name == "Upper").unwrap();
    let k = on_upper(&m);
    let seat = m.seat("hat", "body", "upper").unwrap();
    let h = seat.height;
    assert!(seat.bone == "Upper" && (seat.rest.w_axis.truncate() - rest.1.w_axis.truncate()).length() < 1e-5);
    // Moved: along the bone's own axes, at rest and bent.
    fitted(&mut m, &[PartFit { bone: "upper".into(), offset: [0.1, 0.2, 0.0], ..Default::default() }]);
    for (clip, was) in [(None, &rest), (Some("bend"), &bent)] {
        let now = points(&m, "body", clip);
        let want = was.1.transform_vector3(vec3(0.1, 0.2, 0.0) * h);
        assert!((now.0[k] - was.0[k] - want).length() < 1e-4, "{clip:?}: {} for {want}", now.0[k] - was.0[k]);
    }
    let turned_way = (bent.1.transform_vector3(Vec3::Y) - Vec3::Y).length();
    assert!(turned_way > 0.1, "the clip turns the bone: {turned_way}");
    // On a body twice as tall twice as far.
    let tall = m.seat("hat", "other", "Upper").unwrap().height;
    let far = points(&m, "other", None).0[k] - rest.0[k];
    assert!((far - vec3(0.1, 0.2, 0.0) * tall).length() < 1e-4 && tall > h);
    // Turned and sized: about the joint.
    fitted(&mut m, &[PartFit { bone: "Upper".into(), turn: [0.0, 0.0, 90.0], scale: 2.0, ..Default::default() }]);
    let joint = rest.1.w_axis.truncate();
    let (now, was) = (points(&m, "body", None).0[k] - joint, rest.0[k] - joint);
    assert!((now - vec3(-was.y, was.x, was.z) * 2.0).length() < 1e-4, "{now} of {was}");
    // One body its own: the other as before; a bone nobody has does nothing and is said.
    fitted(&mut m, &[PartFit { body: "other".into(), offset: [0.0, 0.1, 0.0], ..Default::default() }]);
    assert_eq!(points(&m, "body", None).0, rest.0);
    assert_ne!(points(&m, "other", None).0, rest.0);
    fitted(&mut m, &[PartFit { bone: "Tail".into(), offset: [0.0, 0.1, 0.0], ..Default::default() }]);
    assert_eq!(points(&m, "body", None).0, rest.0);
    let said = m.check(&db, "hat", false).unwrap();
    assert!(said.iter().any(|l| l.contains("! it is set by the bone Tail")) && said.iter().any(|l| l == "fitted on every figure by Tail: moved 0, 0.1, 0 of its height, turned 0, 0, 0 degrees, size 1"), "{said:?}");
}

/// The kit's own pieces fitted on the hero, as the game poses them walking (live) and as pictures are (still): a helmet stays on the head through the
/// walk, moved by as much in the head's space at every moment; a cloak's sheet and a braid's chains hang from where they were moved to and swing on;
/// without a fit nothing differs. Skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
#[test]
fn fitted_pieces_follow_the_walk_and_their_cloth_goes_along() {
    use crate::defs::PartFit;
    let done = std::thread::spawn(|| {
        if let Err(e) = gfx::init_headless(64, 64) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let (mut m, db) = library_figure("hero");
        let of = |slot: &str, cloth: fn(&Loaded) -> bool| db.models.iter().find(|d| d.part.as_ref().is_some_and(|p| p.slot == slot) && m.get(&d.id).is_some_and(cloth)).unwrap_or_else(|| panic!("no {slot}")).id.clone();
        let pieces = [of("headwear", |_| true), of("cloak", |l| l.grid.is_some()), of("hair", |l| l.grid.is_none() && l.rig.is_some())];
        let look = Appearance { model: "hero".into(), ..Default::default() };
        let walk = m.get("hero").unwrap().def.clip_of("walk").unwrap().clip.clone();
        // Each piece's points and how the bone `Head` is turned and placed, at four moments.
        let poses = |m: &Models, piece: &str, still: bool| -> Vec<(Vec<Vec3>, Mat4, Vec<Mat4>)> {
            let l = m.get("hero").unwrap();
            let gear = Gear::default();
            let head = l.model.node("Head").unwrap();
            let clip = l.model.clip(&walk);
            (0..4)
                .map(|k| {
                    let req = PoseReq { look: &look, gear: &gear, anim: "walk", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
                    let time = clip.unwrap().duration * k as f32 / 4.0;
                    let p = posed_in(l, &[m.get(piece).unwrap()], None, &|_| None, &db, &req, (clip, 0.0), time, still);
                    let points = p.pieces[0].vertices.iter().map(|v| v.position).collect();
                    (points, p.turn * p.world[head], p.parts[1].bones.clone())
                })
                .collect()
        };
        let h = m.get("hero").unwrap().height;
        let off = [0.0, 0.03, -0.02];
        for piece in &pieces {
            for still in [true, false] {
                let was = poses(&m, piece, still);
                let mut d = db.model(piece).unwrap().clone();
                d.part.as_mut().unwrap().fitted = vec![PartFit { bone: "Head".into(), ..Default::default() }];
                assert!(m.set_def(&d));
                let same = poses(&m, piece, still);
                assert!(was.iter().zip(&same).all(|(a, b)| a.0 == b.0 && a.2 == b.2), "{piece}: nothing said, nothing moved");
                d.part.as_mut().unwrap().fitted[0].offset = off;
                assert!(m.set_def(&d));
                let now = poses(&m, piece, still);
                let middle = |p: &[Vec3]| p.iter().fold(Vec3::ZERO, |a, b| a + *b) / p.len() as f32;
                for (a, b) in was.iter().zip(&now) {
                    let way = a.1.transform_vector3(Vec3::from(off) * h);
                    let went = middle(&b.0) - middle(&a.0);
                    if piece == &pieces[0] {
                        assert!(a.0.iter().zip(&b.0).all(|(p, q)| (*q - *p - way).length() < 1e-3 * h), "{piece} goes with the head: {went} for {way}");
                    } else {
                        // (Cloth falls as it will from there: about as far, never to somewhere else.)
                        assert!(b.0.iter().all(|p| p.is_finite()) && (went - way).length() < 0.03 * h && went.length() > 0.01 * h, "{piece} still={still}: {went} for {way}");
                    }
                }
                // It isn't stiff now: settled in the clip's poses its points lie otherwise beside the head (a live one is swung on frame by frame: `moving`).
                if !still {
                    assert!(m.set_def(db.model(piece).unwrap()));
                    continue;
                }
                let beside = |s: &(Vec<Vec3>, Mat4, Vec<Mat4>)| -> Vec<Vec3> { s.0.iter().map(|p| s.1.inverse().transform_point3(*p)).collect() };
                let (a, b) = (beside(&now[0]), beside(&now[2]));
                let most = a.iter().zip(&b).map(|(p, q)| p.distance(*q)).fold(0.0, f32::max);
                assert_eq!(most > 1e-3 * h, piece != &pieces[0], "{piece}: {most}");
                assert!(m.set_def(db.model(piece).unwrap()));
            }
        }
    });
    done.join().unwrap();
}
