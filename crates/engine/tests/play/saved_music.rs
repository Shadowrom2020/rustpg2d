//! What the player hears after loading is what they heard when saving (0.45): a track a script started on a map without music
//! of its own, silence, a map's own music, and a script's track over a map's own. (Until then the map's own music alone came
//! back, and on a map without any whatever had played before the load went on.)

use rustpg_engine::map::Map;
use rustpg_engine::runtime::Game;

use crate::common::{field, frames, start, until, Scratch};
use crate::testroom::{open, run};

fn plays(g: &Game) -> String {
    field(g, "music").trim_start_matches("Some(\"").trim_end_matches("\")").to_string()
}

/// Saved with `saved` playing, loaded while `other` plays.
fn back(g: &mut Game, saved: &str, other: &str, want: &str) {
    run(g, &format!(r#"play_music("{saved}")"#), 10);
    g.save_game("tune").expect("saved");
    run(g, &format!(r#"play_music("{other}")"#), 10);
    assert_ne!(plays(g), want, "something else plays before loading");
    g.load_game("tune").expect("loaded");
    frames(g, 5);
    assert!(until(g, 300, |g| !g.fading()), "loaded: {}", g.status());
    frames(g, 5);
    assert_eq!(plays(g), want, "saved with '{saved}', loaded over '{other}'");
}

#[test]
fn a_load_plays_what_played_when_saving() {
    if !start("saved_music::a_load_plays_what_played_when_saving", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("saved_music");
    let mut g = open(&tmp, "quiet", 16, (4, 6), |m: &mut Map| m.music.clear(), |_| {});
    back(&mut g, "music_verdant_realm", "music_village", "music_verdant_realm");
    back(&mut g, "", "music_village", "None");
    drop(g);
    let tmp = Scratch::new("saved_music_own");
    let mut g = open(&tmp, "loud", 16, (4, 6), |m: &mut Map| m.music = "music_village".into(), |_| {});
    back(&mut g, "music_village", "music_verdant_realm", "music_village");
    back(&mut g, "music_verdant_realm", "music_village", "music_verdant_realm");
}
