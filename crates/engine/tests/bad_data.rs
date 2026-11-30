//! "The game never panics on bad data": a copy of the example project spoiled a little differently
//! each round (definitions removed so placed things and the hero's bag point at nothing, fields
//! emptied, ids broken, a model, a sheet, a sound and a script file missing or garbled) must start,
//! enter every map and play on with a few keys pressed, logging what it can't use instead of
//! stopping. Deterministic: the rounds are seeded. Two rounds by default (about ten seconds);
//! `RUSTPG2D_BAD_DATA_ROUNDS=N` (and `RUSTPG2D_BAD_DATA_FIRST=K`, the first round's number) look
//! further: 40 rounds found nothing when the test was written (0.36.2).
//!
//! Needs a graphics adapter (the game draws every frame). Without one the test is skipped, unless
//! `RUSTPG2D_GPU_TESTS=1` asks for it (CI does, with Vulkan's software renderer).

use std::path::{Path, PathBuf};

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::KeyCode;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{input, Arrival, Game, StartOptions};

/// A scratch copy of the example project (without save games).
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

/// A small seeded generator (xorshift): the same rounds every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

/// Spoils the project `p` (whose folder is a scratch copy) in `n` ways; returns what was done.
fn spoil(p: &mut Project, rng: &mut Rng, n: usize) -> Vec<String> {
    let mut done = Vec::new();
    // (The maps but the one the game starts on, and their files.)
    let other_maps: Vec<(String, PathBuf)> = p.list_maps().into_iter().filter(|m| *m != p.config.start_map).map(|m| (m.clone(), p.map_path(&m))).collect();
    let db = &mut p.db;
    for _ in 0..n {
        let what = match rng.below(26) {
            0 if !db.characters.is_empty() => format!("character {} removed", db.characters.remove(rng.below(db.characters.len())).id),
            1 if !db.props.is_empty() => format!("prop {} removed", db.props.remove(rng.below(db.props.len())).id),
            2 if !db.items.is_empty() => format!("item {} removed", db.items.remove(rng.below(db.items.len())).id),
            3 if !db.props.is_empty() => {
                let k = rng.below(db.props.len());
                db.props[k].states.clear();
                db.props[k].default_state = "nowhere".into();
                format!("prop {} without states", db.props[k].id)
            }
            4 if !db.characters.is_empty() => {
                let k = rng.below(db.characters.len());
                db.characters[k].appearance.model = "no_such_model".into();
                db.characters[k].hitbox = [0.0, 0.0];
                format!("character {} with a missing model and no hitbox", db.characters[k].id)
            }
            5 if !db.items.is_empty() => {
                let k = rng.below(db.items.len());
                let it = &mut db.items[k];
                it.name.clear();
                it.icon.sheet = "no_such_sheet".into();
                it.max_stack = 0;
                format!("item {} emptied", it.id)
            }
            6 if !db.sheets.is_empty() => {
                let k = rng.below(db.sheets.len());
                let _ = std::fs::remove_file(p.root.join(&db.sheets[k].image));
                format!("sheet {}'s picture {} removed", db.sheets[k].id, db.sheets[k].image)
            }
            7 if !db.models.is_empty() => {
                let k = rng.below(db.models.len());
                let _ = std::fs::write(p.root.join(&db.models[k].file), b"not a glb");
                format!("model {}'s file {} garbled", db.models[k].id, db.models[k].file)
            }
            8 if !db.models.is_empty() => {
                let k = rng.below(db.models.len());
                let _ = std::fs::remove_file(p.root.join(&db.models[k].file));
                format!("model {}'s file {} removed", db.models[k].id, db.models[k].file)
            }
            9 if !db.sounds.is_empty() => {
                let k = rng.below(db.sounds.len());
                let _ = std::fs::remove_file(p.root.join(&db.sounds[k].file));
                format!("sound {}'s file {} removed", db.sounds[k].id, db.sounds[k].file)
            }
            10 => {
                let scripts: Vec<PathBuf> = std::fs::read_dir(p.root.join("scripts")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
                if scripts.is_empty() {
                    continue;
                }
                let f = &scripts[rng.below(scripts.len())];
                if rng.below(2) == 0 {
                    let _ = std::fs::remove_file(f);
                    format!("script {} removed", f.display())
                } else {
                    let _ = std::fs::write(f, "fn broken( { let x = ; }\nfn talk() { undefined_function(1, 2); }\n");
                    format!("script {} garbled", f.display())
                }
            }
            11 if !db.sheets.is_empty() => {
                let k = rng.below(db.sheets.len());
                db.sheets[k].frame_w = 0;
                db.sheets[k].frame_h = 0;
                format!("sheet {} with frames of no size", db.sheets[k].id)
            }
            12 if !db.quests.is_empty() => {
                let k = rng.below(db.quests.len());
                db.quests[k].stages.clear();
                format!("quest {} without stages", db.quests[k].id)
            }
            13 if !db.materials.is_empty() => format!("material {} removed", db.materials.remove(rng.below(db.materials.len())).id),
            14 if !db.models.is_empty() => format!("model {} removed", db.models.remove(rng.below(db.models.len())).id),
            15 if !db.races.is_empty() => format!("race {} removed", db.races.remove(rng.below(db.races.len())).id),
            16 => {
                p.config.player = "no_such_hero".into();
                "the hero's character missing".into()
            }
            17 if !db.classes.is_empty() => format!("class {} removed", db.classes.remove(rng.below(db.classes.len())).id),
            18 => {
                let _ = std::fs::remove_dir_all(p.root.join("fonts"));
                let _ = std::fs::write(p.root.join("lang/de.ron"), "(texts: {\"broken");
                "fonts removed, the German translation garbled".into()
            }
            19 => {
                p.config.inventory_size = 0;
                "an inventory of no slots".into()
            }
            20 if !db.spells.is_empty() => format!("spell {} removed", db.spells.remove(rng.below(db.spells.len())).id),
            21 if !db.animations.is_empty() => {
                let k = rng.below(db.animations.len());
                let id = db.animations[k].id.clone();
                db.animations[k] = rustpg2d_engine::animations::AnimationDef { id: id.clone(), ..Default::default() };
                format!("animation {id} emptied")
            }
            22 if !db.sheets.is_empty() => {
                let k = rng.below(db.sheets.len());
                let _ = std::fs::write(p.root.join(&db.sheets[k].image), b"\x89PNG\r\n\x1a\nbroken");
                format!("sheet {}'s picture garbled", db.sheets[k].id)
            }
            23 if !db.characters.is_empty() => {
                let k = rng.below(db.characters.len());
                db.characters[k].speed = f32::NAN;
                db.characters[k].hitbox = [-40.0, -20.0];
                format!("character {} with no speed (NaN) and a negative hitbox", db.characters[k].id)
            }
            24 if !db.props.is_empty() => {
                let k = rng.below(db.props.len());
                db.props[k].hitbox = [-64.0, 0.0];
                format!("prop {} with a negative hitbox", db.props[k].id)
            }
            25 if !other_maps.is_empty() => {
                let (m, file) = &other_maps[rng.below(other_maps.len())];
                let _ = std::fs::write(file, b"R2DMAP garbage");
                format!("map {m} garbled")
            }
            _ => continue,
        };
        done.push(what);
    }
    db.reindex();
    done
}

/// Keys pressed now and then: walking, talking / using, the inventory, the map, the journal (each
/// closes what it opened). Not Escape: the pause menu it opens may be left by *Quit to main menu*.
const KEYS: [KeyCode; 8] = [KeyCode::Up, KeyCode::Down, KeyCode::Left, KeyCode::Right, KeyCode::E, KeyCode::I, KeyCode::M, KeyCode::J];

#[test]
fn spoiled_projects_start_and_play_without_panicking() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 360) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-bad-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 20.0));
    let rounds: u64 = std::env::var("RUSTPG2D_BAD_DATA_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    let started = std::time::Instant::now();
    let first: u64 = std::env::var("RUSTPG2D_BAD_DATA_FIRST").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for round in first..first + rounds {
        let root = tmp.join(format!("proj{round}"));
        copy(&example, &root);
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (round + 1).wrapping_mul(0x1234_5678_9ABC_DEF1));
        let mut project = Project::load(&root).expect("the example project loads");
        let maps: Vec<String> = project.list_maps();
        let spoiled = spoil(&mut project, &mut rng, 12);
        eprintln!("[bad data] round {round}: {}", spoiled.join("; "));
        rustpg2d_engine::srd::dice::seed(round + 1);
        let start = StartOptions { title: false, ..Default::default() };
        let mut game = Game::new(project, start).unwrap_or_else(|e| panic!("round {round} ({}): the game doesn't start: {e:#}", spoiled.join("; ")));
        let frame = |game: &mut Game, rng: &mut Rng| {
            let key = KEYS[rng.below(KEYS.len() * 3) % KEYS.len()];
            if rng.below(4) == 0 {
                input::inject(&[key], &[key]);
            } else if key == KeyCode::Up || key == KeyCode::Down || key == KeyCode::Left || key == KeyCode::Right {
                input::inject(&[key], &[]);
            } else {
                input::inject(&[], &[]);
            }
            gfx::begin_frame();
            game.frame();
            gfx::end_frame();
        };
        let map_of = |game: &Game| game.status().split_whitespace().find_map(|w| w.strip_prefix("map=").map(str::to_string)).unwrap_or_default();
        // Every map entered (through its fade) and played a moment.
        let mut missed = Vec::new();
        for map in &maps {
            game.transition(map, Arrival::Spawn("start".into()));
            let mut n = 0;
            while map_of(&game) != *map && n < 60 {
                frame(&mut game, &mut rng);
                n += 1;
            }
            if map_of(&game) != *map && !spoiled.contains(&format!("map {map} garbled")) {
                missed.push(map.clone());
            }
            for _ in 0..6 {
                frame(&mut game, &mut rng);
            }
        }
        // Then ten seconds of play.
        for _ in 0..200 {
            frame(&mut game, &mut rng);
        }
        let status = game.status();
        let state: Vec<&str> = status.split_whitespace().filter(|w| ["map=", "menu=", "window=", "worldmap=", "dialog=", "cutscene=", "combat=", "input="].iter().any(|k| w.starts_with(k))).collect();
        assert!(missed.is_empty(), "round {round} ({}): never entered {missed:?}; {}", spoiled.join("; "), state.join(" "));
    }
    eprintln!("[bad data] {rounds} rounds in {:.1} s", started.elapsed().as_secs_f32());
    let _ = std::fs::remove_dir_all(&tmp);
}
