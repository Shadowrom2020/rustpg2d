//! What the editor's Play tab asks of the game: *Try it* plays one event of a thing alone
//! (`Game::raise_one`), and a game made in the editor's process takes the models and pictures
//! the editor has loaded instead of reading them again (`render::shared`), unless their files
//! or definitions changed.
//!
//! Needs a graphics adapter (skipped without one, unless `RUSTPG_GPU_TESTS=1`). One test: the
//! environment and the process-wide sharing switch are this binary's own.

use std::path::{Path, PathBuf};

use rustpg_engine::defs::{ModelDef, PropDef, TextureDef};
use rustpg_engine::entity::EntityInstance;
use rustpg_engine::events::TriggerOn;
use rustpg_engine::gfx;
use rustpg_engine::map::Map;
use rustpg_engine::project::{Project, ProjectConfig};
use rustpg_engine::render::{shared, Assets};
use rustpg_engine::runtime::{EventAt, EventOwner, Game, StartOptions};

/// A trigger in the defs' own words.
fn trigger(text: &str) -> rustpg_engine::events::Trigger {
    ron::from_str(text).unwrap()
}

/// A small project: a map with a box whose definition and placement both have events, a sheet and
/// a model.
fn project(root: &Path) -> Project {
    let mut config = ProjectConfig::new("Try");
    config.start_map = "m".into();
    let mut db = rustpg_engine::defs::Database::default();
    db.props.push(PropDef {
        id: "box".into(),
        name: "Box".into(),
        triggers: vec![trigger("(on: Interact, actions: [SetFlag(name: \"def_a\", value: true)])"), trigger("(on: Interact, actions: [SetFlag(name: \"def_b\", value: true)])")],
        ..Default::default()
    });
    // (Placed nowhere: *Try it* plays it for a stand-in.)
    db.props.push(PropDef { id: "chest".into(), name: "Chest".into(), triggers: vec![trigger("(on: Interact, actions: [SetFlag(name: \"def_chest\", value: true)])")], ..Default::default() });
    db.textures.push(TextureDef { id: "pic".into(), image: "textures/pic.png".into(), frame_w: 4, frame_h: 4, ..Default::default() });
    db.models.push(ModelDef::new("hoe", "models/hoe.glb"));
    std::fs::create_dir_all(root.join("textures")).unwrap();
    std::fs::create_dir_all(root.join("models")).unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(root.join("scripts/main.rhai"), "fn fine() { 1 }\n\nfn boom() {\n    throw \"it broke\";\n}\n").unwrap();
    std::fs::write(root.join("textures/pic.png"), picture(8, [200, 40, 40, 255])).unwrap();
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project/models/hoe.glb"), root.join("models/hoe.glb")).unwrap();
    let mut map = Map::new("m", 12, 12);
    let mut b: EntityInstance = ron::from_str("(uid: 1, kind: Prop, def: \"box\", x: 176.0, y: 176.0)").unwrap();
    b.triggers = vec![
        trigger("(on: Interact, actions: [SetFlag(name: \"own_a\", value: true)])"),
        trigger("(on: Interact, once: true, actions: [SetFlag(name: \"own_b\", value: true)])"),
        trigger("(on: Interact, conditions: [(cond: Flag(name: \"never\"))], actions: [SetFlag(name: \"own_c\", value: true)])"),
    ];
    map.entities.push(b);
    let p = Project { root: root.to_path_buf(), config, db };
    p.save_config().unwrap();
    p.save_defs().unwrap();
    p.save_map(&map).unwrap();
    Project::load(root).unwrap()
}

fn picture(side: u32, px: [u8; 4]) -> Vec<u8> {
    rustpg_engine::imageio::Rgba { w: side, h: side, px: px.repeat((side * side) as usize) }.encode().unwrap()
}

/// A few frames: what was raised runs.
fn run(game: &mut Game) {
    for _ in 0..20 {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

fn flags(game: &Game) -> Vec<&str> {
    let mut f: Vec<&str> = game.world.story.flags.iter().map(String::as_str).filter(|f| f.starts_with("own_") || f.starts_with("def_")).collect();
    f.sort();
    f
}

#[test]
fn the_editor_plays_one_event_and_shares_what_it_loaded() {
    let required = std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 400) {
        assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg-editor-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::env::set_var("RUSTPG_MUTE", "1");
    std::env::set_var("RUSTPG_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    let root = tmp.join("proj");
    let p = project(&root);

    // The game's own binary shares nothing: two loads are two.
    let (a, b) = (Assets::load(&p), Assets::load(&p));
    assert!(a.errors.is_empty(), "{:?}", a.errors);
    assert!(a.sheets["pic"].texture() != b.sheets["pic"].texture() && !a.models.shares(&b.models, "hoe"));

    // *Try it*: one event alone.
    let start = || StartOptions { map: Some("m".into()), title: false, silent: true, ..Default::default() };
    let mut game = Game::new(Project::load(&root).unwrap(), start()).unwrap();
    // (Its sheets' pictures are on the card alone, their sizes kept; the editor keeps them.)
    assert!(game.assets.sheets["pic"].image.is_none() && game.assets.sheets["pic"].width > 0 && a.sheets["pic"].image.is_some());
    // (A model's picture too, once its texture is made, when nothing reads it again: no colour features.)
    let hoe = |game: &Game| game.assets.models.texture_image("hoe").map(|i| i.width);
    assert!(hoe(&game).is_some_and(|w| w > 0) && game.assets.models.still_texture("hoe").is_some());
    assert_eq!(hoe(&game), None);
    let interact = TriggerOn::Interact;
    assert!(game.raise_one(&interact, EventOwner::Entity(1), EventAt::Own(1)));
    run(&mut game);
    assert_eq!(flags(&game), ["own_b"]);
    // (It plays once: kept as played.)
    assert!(!game.raise_one(&interact, EventOwner::Entity(1), EventAt::Own(1)));
    // Its conditions don't hold: nothing.
    assert!(!game.raise_one(&interact, EventOwner::Entity(1), EventAt::Own(2)));
    // The definition's second event, alone.
    assert!(game.raise_one(&interact, EventOwner::Entity(1), EventAt::Definition(1)));
    run(&mut game);
    assert_eq!(flags(&game), ["def_b", "own_b"]);
    // No such event, or one waiting for something else.
    assert!(!game.raise_one(&interact, EventOwner::Entity(1), EventAt::Own(7)));
    assert!(!game.raise_one(&TriggerOn::Enter, EventOwner::Entity(1), EventAt::Own(0)));
    // Raised as the game does: every event waiting for it whose conditions hold.
    assert!(game.raise(&interact, EventOwner::Entity(1)));
    run(&mut game);
    assert_eq!(flags(&game), ["def_a", "def_b", "own_a", "own_b"]);
    // A definition placed nowhere: a stand-in beside the hero, in this game alone, its event
    // played for it.
    let stand_in = game.add_stand_in(rustpg_engine::entity::EntityKind::Prop, "chest").expect("a free tile beside the hero");
    assert!(game.raise_one(&interact, EventOwner::Entity(stand_in), EventAt::Definition(0)));
    run(&mut game);
    assert_eq!(flags(&game), ["def_a", "def_b", "def_chest", "own_a", "own_b"]);
    assert!(game.add_stand_in(rustpg_engine::entity::EntityKind::Prop, "no_such_prop").is_none());
    assert!(Project::load(&root).unwrap().load_map("m").unwrap().entities.iter().all(|e| e.def != "chest"), "never in the map's file");
    drop(game);

    // A line run in the developer console that fails is a script error too (the editor's
    // *Script errors* panel lists it), besides its line in the console.
    let mut game = Game::new(Project::load(&root).unwrap(), StartOptions { dev: true, ..start() }).unwrap();
    game.console_command("fine()");
    assert!(game.script_errors().is_empty(), "{:?}", game.script_errors());
    game.console_command("boom()");
    let errors = game.script_errors();
    assert!(errors.len() == 1 && errors[0].starts_with("console boom(): ") && errors[0].contains("it broke") && errors[0].contains("in call to function 'boom'"), "{errors:?}");
    assert_eq!(game.console_lines().iter().filter(|l| l.starts_with("error: console boom()")).count(), 1, "once in the console: {:?}", game.console_lines());
    // `times`: the calls timed (a dev game times them), the function that took the most below.
    game.console_command("call fine");
    game.console_command("times 3");
    let lines = game.console_lines();
    let at = lines.iter().rposition(|l| l == "> times 3").expect("the line typed");
    assert!(lines[at + 1].starts_with("script calls in the last ") && lines[at + 2..].iter().any(|l| l.starts_with("fine: 1 call, ")), "{:?}", &lines[at..]);
    game.console_command("times clear");
    game.console_command("times");
    let lines = game.console_lines();
    assert!(lines.last().is_some_and(|l| l.starts_with("script calls in the last ") && l.ends_with(": 0, 0.0 ms")), "counted again: {:?}", lines.last());
    drop(game);

    // The editor's process: a game takes what the editor has loaded.
    shared::enable();
    let editor = Assets::load(&p);
    let game = Game::new(Project::load(&root).unwrap(), start()).unwrap();
    assert!(editor.sheets["pic"].texture() == game.assets.sheets["pic"].texture() && game.assets.sheets["pic"].image.is_some());
    assert!(editor.models.shares(&game.assets.models, "hoe") && editor.models.shares(&game.assets.models, "mannequin"));
    // (Every picture kept: the editor reads them.)
    assert!(game.assets.models.still_texture("hoe").is_some() && game.assets.models.texture_image("hoe").is_some() && editor.models.texture_image("hoe").is_some());
    drop(game);

    // A picture painted since, a model's definition changed: read again.
    std::fs::write(root.join("textures/pic.png"), picture(12, [40, 200, 40, 255])).unwrap();
    let mut p2 = Project::load(&root).unwrap();
    p2.db.models[0].height += 8.0;
    let fresh = Assets::load(&p2);
    assert!(fresh.sheets["pic"].texture() != editor.sheets["pic"].texture() && fresh.sheets["pic"].image.as_ref().unwrap().width == 12);
    assert!(!fresh.models.shares(&editor.models, "hoe") && fresh.models.shares(&editor.models, "mannequin"));
    // What no one holds any more is gone: nothing is kept for later.
    drop((editor, fresh, a, b));
    let again = Assets::load(&p2);
    assert_eq!(again.sheets["pic"].image.as_ref().unwrap().width, 12);

    // A picture rewritten with the same length and modified time looks unchanged (what the file
    // system's time step can do to the editor's own saves): forgotten, it is read again.
    let file = root.join("textures/pic.png");
    let before = std::fs::metadata(&file).unwrap();
    let blue = picture(12, [40, 40, 200, 255]);
    assert_eq!(blue.len() as u64, before.len(), "the same length as the green one");
    std::fs::write(&file, &blue).unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(before.modified().unwrap()).unwrap();
    let alike = Assets::load(&p2);
    assert!(alike.sheets["pic"].texture() == again.sheets["pic"].texture(), "the same stamp: the old picture is taken");
    rustpg_engine::sys::file_changed(&file);
    let read = Assets::load(&p2);
    assert!(read.sheets["pic"].texture() != again.sheets["pic"].texture());
    assert_eq!(read.sheets["pic"].image.as_ref().unwrap().bytes[..4], [40, 40, 200, 255], "the new pixels");
    // (Shared again from then on, until the next write.)
    assert!(Assets::load(&p2).sheets["pic"].texture() == read.sheets["pic"].texture());
    drop((again, alike, read));
    let _ = std::fs::remove_dir_all(&tmp);
}
