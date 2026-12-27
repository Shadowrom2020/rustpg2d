//! The report `RUSTPG_PERF=1` prints (`crate::perf`, `runtime/timing.rs`), read as `scripts/perf/measure.sh` reads it: a game of
//! its own is started with it, plays a few seconds in and out of a fight, and its `[perf]` lines are looked at: every step of
//! loading in its order, the first frame, a line a second with the systems' times, the fight's rounds, a save.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::runtime::Game;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, press, put, FOE};

const NAME: &str = "perf_report::the_perf_report_tells_loading_frames_and_fights";

/// A frame at a time for `secs` of the real clock: the report counts real seconds.
fn play(g: &mut Game, secs: f32) {
    let began = std::time::Instant::now();
    while began.elapsed().as_secs_f32() < secs {
        frames(g, 1);
    }
}

fn game() {
    let tmp = Scratch::new("perf_report");
    let mut game = testroom::open(&tmp, "perfroom", 20, (3, 6), |m| _ = put(m, EntityKind::Character, FOE, "Foe", 17, 9), |p| p.config.day_minutes = 0.0);
    let g = &mut game;
    testroom::hit_points(g, 5000, 5000);
    play(g, 1.5);
    press(g, KeyCode::F5);
    g.turn_command("ai player on");
    g.turn_command("fast on");
    // (The foe is out of sight until then: seconds without a fight come first.)
    testroom::run(g, r#"place("player", 14, 9)"#, 2);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "{}", g.status());
    // (`combat=ROUND:WHO:…`)
    let round = |g: &Game| field(g, "combat").split(':').next().and_then(|r| r.parse::<u32>().ok()).unwrap_or(0);
    assert!(until(g, 4000, |g| round(g) >= 3), "three rounds: {}", field(g, "combat"));
    play(g, 1.5);
}

/// The number after `key=` in `line`.
fn number(line: &str, key: &str) -> f64 {
    let at = line.find(&format!(" {key}=")).unwrap_or_else(|| panic!("no {key}= in {line}")) + key.len() + 2;
    let v = &line[at..];
    let end = v.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').unwrap_or(v.len());
    v[..end].parse().unwrap_or_else(|_| panic!("{key} is no number in {line}"))
}

#[test]
fn the_perf_report_tells_loading_frames_and_fights() {
    if !crate::common::start(NAME, 640, 360, 1.0 / 20.0) {
        return;
    }
    // (In the test's own process already: the game that reports is one more, so what it prints can be read.)
    if std::env::var("RUSTPG_PERF").is_ok_and(|v| v == "1") {
        return game();
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap()).args([NAME, "--exact", "--nocapture", "--test-threads", "1"]).env("RUSTPG_PERF", "1").output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{}\n{said}", String::from_utf8_lossy(&out.stdout));
    let lines: Vec<&str> = said.lines().filter_map(|l| l.strip_prefix("[perf] ")).collect();
    let at = |start: &str| lines.iter().position(|l| l.starts_with(start)).unwrap_or_else(|| panic!("no line {start}…:\n{}", lines.join("\n")));

    // Loading: its steps one after the other, each with its time, together no longer than the whole; then the first frame.
    let steps = ["materials", "sheets", "models", "map_read", "fonts", "scripts", "setup", "enter_map"].map(|s| at(&format!("load step={s} ms=")));
    let made = at("load step=game_made ms=");
    assert!(steps.iter().all(|s| *s < made) && made < at("load first_frame ms="), "in their order: {steps:?} {made}");
    let sum: f64 = steps.iter().map(|s| number(lines[*s], "ms")).sum();
    assert!(sum > 0.0 && sum <= number(lines[made], "ms") + number(lines[at("load step=materials")], "ms") + 1.0, "{sum} of {}", lines[made]);
    assert!(number(lines[at("load first_frame")], "ms") > number(lines[made], "at_ms"));

    // A line a second: outside the fight and in it, with the map and who fights; the systems after each.
    let seconds: Vec<usize> = (0..lines.len()).filter(|k| lines[*k].starts_with("fps=")).collect();
    let (calm, fights): (Vec<usize>, Vec<usize>) = seconds.iter().partition(|k| lines[**k].contains(" fight=0 "));
    assert!(!calm.is_empty() && !fights.is_empty(), "{}", lines.join("\n"));
    assert!(calm.iter().max() < fights.iter().max(), "the fight came after");
    for k in &seconds {
        assert!(lines[*k].ends_with("map=perfroom") && number(lines[*k], "update_ms") >= 0.0 && number(lines[*k], "entities") >= 1.0, "{}", lines[*k]);
        assert!(lines[k + 1].starts_with("systems frames="), "{}", lines[k + 1]);
        for system in ["entities", "player", "occupancy"] {
            assert!(lines[k + 1].contains(&format!(" {system}=")), "{system}: {}", lines[k + 1]);
        }
    }
    let last = lines[*fights.last().unwrap()];
    assert!(last.contains(" fight=2 ") && number(last, "round") >= 2.0, "{last}");
    assert!(lines[fights.last().unwrap() + 1].contains(" fight="), "the fight's own time: {}", lines[fights.last().unwrap() + 1]);

    // The rounds, one after the other, each of the two fighters and with the time it took.
    let rounds: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("fight round=")).collect();
    assert!(rounds.len() >= 2, "{rounds:?}");
    for (k, r) in rounds.iter().enumerate() {
        assert!(number(r, "round") as usize == k + 1 && number(r, "fighters") == 2.0 && number(r, "ms") >= 0.0, "{rounds:?}");
    }
    // The save, and what the game holds.
    for start in ["save step=serialise ms=", "save step=handed ms=", "mem at=", "held at=", "held_more at="] {
        at(start);
    }
}
