//! Bodies (`runtime/bodies.rs`): a defeated character whose model has a `die` clip falls in it, and
//! is out of everything from the moment it is defeated: the fight's order and its foes, the
//! pointer, the tile it stood on; the fight's end waits for the fall; a figure without the clip is
//! gone at once as before; a save made while a body falls loads it as defeated. On a scratch copy
//! of the example with a test room: the hero, two foes and a friend whose model (the two-bone test
//! model) has a `die` clip of one second, and a foe in the same model mapped without one.
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::defs::{ClipMap, ModelDef};
use rustpg2d_engine::entity::{EntityInstance, EntityKind};
use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::map::Map;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg2d_engine::runtime::{Game, StartOptions};

/// A scratch copy of the example project (without save games).
fn example_copy(to: &Path) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), to);
}

/// One field of the game's status line.
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

/// The `combat=` field whole (it holds spaces: `R:WHO:…[+player:12/12 -Foe:7/7 …]`).
fn combat(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" combat=").expect("combat=");
    let rest = &status[at + 8..];
    if rest.starts_with("off") {
        return "off".into();
    }
    rest[..rest.find(']').map_or(rest.len(), |k| k + 1)].to_string()
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

/// Feet of a character on tile (x, y), in world pixels.
fn feet(x: i32, y: i32) -> (f32, f32) {
    (x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0)
}

/// The test room `deathtest` (16 x 12 tiles of grass): two foes at 7,5 and 9,3, the friend at 3,9,
/// a foe whose model has no `die` clip at 11,2. Returns it and the friend's uid.
fn test_room() -> (Map, u32) {
    let mut m = Map::new("deathtest", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let mut friend = 0;
    for (def, name, x, y) in [("faller_foe", "FoeA", 7, 5), ("faller_foe", "FoeB", 9, 3), ("faller_friend", "Friend", 3, 9), ("stiff_foe", "Stiff", 11, 2)] {
        let uid = m.alloc_uid();
        if name == "Friend" {
            friend = uid;
        }
        let (fx, fy) = feet(x, y);
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, fx, fy);
        e.name = name.into();
        m.entities.push(e);
    }
    (m, friend)
}

#[test]
fn a_defeated_figure_falls_in_its_die_clip_out_of_everything_at_once() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-death-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    example_copy(&tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    rustpg2d_engine::srd::dice::seed(3);
    let root = tmp.join("proj");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model_two_bones.glb"), root.join("models/faller.glb")).unwrap();
    let (room, friend_uid) = test_room();
    rustpg2d_engine::map::io::save(&room, &root.join("maps").join("deathtest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"deathtest\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();

    // The model: its one clip "bend" (1 s) is its walk, its idle and its die; the same file
    // without a die (every figure of the starter kit has one since 0.37).
    let mut project = Project::load(&root).expect("the example loads");
    let bend = |anim: &str| ClipMap { anim: anim.into(), clip: "bend".into(), fps: 10.0, hit: None };
    project.db.models.push(ModelDef { clips: vec![bend("walk"), bend("idle"), bend("die")], ..ModelDef::new("faller", "models/faller.glb") });
    project.db.models.push(ModelDef { clips: vec![bend("walk"), bend("idle")], ..ModelDef::new("stiff", "models/faller.glb") });
    // Foes and a friend made from the example's guard (its stat block), in that model.
    let guard = project.db.character("guard").expect("the example's guard").clone();
    let mut foe = guard.clone();
    (foe.id, foe.name, foe.hostile, foe.faction) = ("faller_foe".into(), "Faller".into(), true, "monsters".into());
    foe.appearance.model = "faller".into();
    foe.triggers.clear();
    let mut friend = foe.clone();
    (friend.id, friend.hostile, friend.faction) = ("faller_friend".into(), false, String::new());
    let mut stiff = foe.clone();
    (stiff.id, stiff.name) = ("stiff_foe".into(), "Stiff".into());
    stiff.appearance.model = "stiff".into();
    project.db.characters.extend([foe, friend, stiff]);
    project.db.reindex();
    let start = StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");

    // The foes see the hero: a fight.
    for _ in 0..600 {
        frames(&mut game, 1);
        if combat(&game) != "off" && combat(&game).contains("FoeB") {
            break;
        }
    }
    let order = combat(&game);
    assert!(order.contains("FoeA") && order.contains("FoeB"), "a fight with both foes: {order}");
    assert_eq!(field(&game, "bodies"), "-");

    // The pointer over FoeA finds it (where it stands now: `foes=` "FoeA:HP/MAX@X,Y").
    let foes = field(&game, "foes");
    let tile = foes.split("\"FoeA:").nth(1).and_then(|s| s.split('@').nth(1)).and_then(|s| s.split('"').next()).expect("FoeA in foes=").to_string();
    let (fx, fy) = tile.split_once(',').map(|(x, y)| (x.parse::<f32>().unwrap(), y.parse::<f32>().unwrap())).unwrap();
    // (Its feet, and up its body: what the pointer finds at each.)
    let pointed_at = |game: &mut Game| {
        let feet = game.tile_to_screen(fx + 0.5, fy + 0.95);
        let mut found = Vec::new();
        for up in [2.0, 8.0, 16.0, 24.0, 32.0] {
            inject_mouse(Some(MouseInject { pos: feet - vec2(0.0, up), ..Default::default() }));
            frames(game, 2);
            found.extend(game.thing_under_pointer().map(|p| p.name));
        }
        inject_mouse(None);
        found
    };
    assert!(pointed_at(&mut game).iter().any(|n| n == "FoeA"), "the pointer over FoeA finds it");

    // FoeA defeated: at once out of the order, the foes, the pointer; its body falls in its clip.
    game.console_command("heal_character(\"FoeA\", -100)");
    frames(&mut game, 2);
    let bodies = field(&game, "bodies");
    assert!(bodies.starts_with("FoeA:dying@"), "bodies={bodies}");
    let order = combat(&game);
    assert!(order.contains("-FoeAx:0/"), "FoeA out of the turn order: {order}");
    assert!(!field(&game, "foes").contains("FoeA"), "foes={}", field(&game, "foes"));
    let pointed = pointed_at(&mut game);
    assert!(!pointed.iter().any(|n| n == "FoeA"), "the pointer finds no falling body: {pointed:?}");
    assert!(field(&game, "bodies").starts_with("FoeA:dying@"), "still falling: {}", field(&game, "bodies"));
    // Its tile is free: the hero's move there (on the hero's turn) is taken.
    for _ in 0..1200 {
        if combat(&game).split(':').nth(1) == Some("player") {
            break;
        }
        frames(&mut game, 1);
    }
    assert_eq!(combat(&game).split(':').nth(1), Some("player"), "the hero's turn comes: {}", combat(&game));
    let said = game.turn_command(&format!("move {fx} {fy}"));
    for _ in 0..240 {
        frames(&mut game, 1);
        if field(&game, "tile") == format!("({fx},{fy})") {
            break;
        }
    }
    assert_eq!(field(&game, "tile"), format!("({fx},{fy})"), "the hero walks onto the fallen foe's tile ({said})");

    // The foe without a die clip: gone at once (the burst), no body.
    // (`foes=` whole: it holds spaces.)
    let foes = |game: &Game| {
        let status = game.status();
        let at = status.find(" foes=[").expect("foes=");
        status[at..at + status[at..].find(']').unwrap_or(status.len() - at)].to_string()
    };
    assert!(foes(&game).contains("\"Stiff:"), "the foe without a die clip is there to defeat: {}", foes(&game));
    game.console_command("heal_character(\"Stiff\", -100)");
    frames(&mut game, 2);
    assert!(!foes(&game).contains("\"Stiff:"), "it is defeated: {}", foes(&game));
    assert!(!field(&game, "bodies").contains("Stiff"), "bodies={}", field(&game, "bodies"));

    // The last foe: the fight's end waits for its fall (1 s), not longer than that.
    game.console_command("heal_character(\"FoeB\", -100)");
    let mut waited = 0;
    while combat(&game) != "off" && waited < 600 {
        frames(&mut game, 1);
        waited += 1;
    }
    assert!((50..120).contains(&waited), "the fight ended {waited} frames after the last fall");
    // The bodies go once their clips are over and they have faded.
    frames(&mut game, 120);
    assert_eq!(field(&game, "bodies"), "-");

    // A save made while a body falls: loaded, it is defeated (no half state).
    game.console_command("heal_character(\"Friend\", -100)");
    frames(&mut game, 10);
    assert!(field(&game, "bodies").starts_with("Friend:dying@"), "bodies={}", field(&game, "bodies"));
    game.save_game("mid").expect("saved while it falls");
    game.finish_writes();
    let saved = std::fs::read_to_string(root.join("saves/mid.ron")).unwrap();
    let entry = saved.find(&format!("{friend_uid}: (")).map(|k| &saved[k..k + 80]).unwrap_or_default();
    assert!(entry.contains("active: false"), "the friend saved as defeated: {entry}");
    game.load_game("mid").expect("loads");
    frames(&mut game, 60);
    assert_eq!(field(&game, "bodies"), "-", "nothing falls after loading");
    assert!(!game.status().contains("Friend:"), "the friend is gone");
    let _ = std::fs::remove_dir_all(&tmp);
}
