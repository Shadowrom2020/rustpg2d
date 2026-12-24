//! A save game written, loaded and written again is the same file: the example played for a while
//! (walking about, talking, opening what is in reach, a few days' hours passing) is saved, the save
//! loaded into the running game and saved again. A field `WorldState` writes but doesn't read back
//! (or reads into something else) shows up as a difference here.

use std::path::Path;

use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{input, Game, StartOptions};

use crate::common::{copy, Scratch};

#[test]
fn a_save_loaded_and_saved_again_is_the_same() {
    if !crate::common::start("save_round_trip::a_save_loaded_and_saved_again_is_the_same", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("save-round-trip");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    rustpg_engine::srd::dice::seed(3);
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let mut game = Game::new(project, StartOptions { title: false, ..Default::default() }).expect("the game starts");
    // Played for a while: walking in a square, E now and then (a door, a sign, someone to talk
    // to: a dialog's next E closes it), the clock moving on as it does.
    let started = std::time::Instant::now();
    let walk = [KeyCode::Up, KeyCode::Right, KeyCode::Down, KeyCode::Left];
    let tile = |game: &Game| game.status().split_whitespace().find(|w| w.starts_with("tile=")).unwrap_or_default().to_string();
    let mut tiles = std::collections::BTreeSet::new();
    for k in 0..2400 {
        if k % 100 == 0 {
            tiles.insert(tile(&game));
        }
        let dir = walk[(k / 40) % 4];
        // (The road out of the village's west gate opens the travel screen, which pauses the game:
        // left with Esc, as a player would who wants to stay.)
        if k % 5 == 0 && game.status().contains(" travel={open") {
            input::inject(&[KeyCode::Escape], &[KeyCode::Escape]);
        } else if k % 25 == 0 {
            input::inject(&[dir, KeyCode::E], &[KeyCode::E]);
        } else {
            input::inject(&[dir], &[]);
        }
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        if k % 20 == 0 {
            game.draw();
        }
        gfx::end_frame();
    }
    input::inject(&[], &[]);
    assert!(tiles.len() > 3, "the hero walked about: {tiles:?}");
    let saves = tmp.join("proj/saves");
    // A save waits while an event runs: step until nothing does.
    let mut first = Err(anyhow::anyhow!("not saved"));
    for _ in 0..200 {
        first = game.save_game("round1");
        if first.is_ok() {
            break;
        }
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
    first.expect("saved");
    let status = game.status();
    let said: Vec<&str> = status.split_whitespace().filter(|w| ["map=", "tile=", "cutscene=", "clock=", "quests="].iter().any(|k| w.starts_with(k))).collect();
    eprintln!("[round trip] after the play: {}", said.join(" "));
    let one = std::fs::read_to_string(saves.join("round1.ron")).unwrap();
    game.load_game("round1").expect("the save loads");
    // Loading fades out and in, the save's map entered when the screen is black: saved once that
    // is over. (A save asked for during the fade waits for the map: `save_while_loading.rs`.)
    for _ in 0..60 {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
        if !game.fading() {
            break;
        }
    }
    game.save_game("round2").expect("saved again");
    let two = std::fs::read_to_string(saves.join("round2.ron")).unwrap();
    eprintln!("[round trip] played and saved in {:.1} s: {} lines", started.elapsed().as_secs_f32(), one.lines().count());
    // What may differ: when it was saved (the real clock), and what the fade's frames added: the
    // play time, the play clock (0.44) and the hour, and the few pixels a villager walking a patrol or a schedule goes on
    // meanwhile (and where it faces).
    let timed = |l: &str| ["    saved_at:", "    play_time:", "    play_clock:", "    hour:"].iter().any(|k| l.starts_with(k));
    let walked = |a: &str, b: &str| {
        let (a, b) = (a.trim(), b.trim());
        if a.starts_with("facing:") && b.starts_with("facing:") {
            return true;
        }
        let number = |l: &str, k: &str| l.strip_prefix(k).and_then(|v| v.trim_end_matches(',').trim().parse::<f32>().ok());
        ["x:", "y:"].iter().any(|k| matches!((number(a, k), number(b, k)), (Some(p), Some(q)) if (p - q).abs() <= 8.0))
    };
    let differ: Vec<String> = one.lines().zip(two.lines()).enumerate().filter(|(_, (a, b))| a != b && !(timed(a) && timed(b)) && !walked(a, b)).take(12).map(|(k, (a, b))| format!("line {}: {a} | {b}", k + 1)).collect();
    if one.lines().count() != two.lines().count() || !differ.is_empty() {
        panic!("the save written again differs ({} and {} lines):\n{}", one.lines().count(), two.lines().count(), differ.join("\n"));
    }
}

/// Why `WorldState` and `Companion` write and read their `CharacterState` by hand (`character.rs`) and not with serde's
/// `flatten`: in RON such a struct is written as a map, and a save, whose structs are `(…)`, is refused.
#[test]
fn serdes_flatten_reads_no_save() {
    use rustpg_engine::character::CharacterState;
    #[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
    struct Flattened {
        uid: u32,
        #[serde(flatten)]
        sheet: CharacterState,
    }
    let text = ron::to_string(&Flattened { uid: 7, sheet: CharacterState { xp: 300, ..Default::default() } }).unwrap();
    assert!(text.starts_with(r#"{"uid":7,"#) && text.ends_with(r#","xp":300}"#), "{text}");
    assert_eq!(ron::from_str::<Flattened>("(uid: 7, xp: 300)").unwrap_err().code, ron::Error::ExpectedMap);
}
