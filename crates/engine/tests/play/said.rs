//! What a game has to say (`say!`) is kept: with its kind, its map and whose event or script it was, each game's own, also
//! what threads say while they load for it (`say.rs`).

use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};
use rustpg_engine::say::{Kind, Line};

use crate::common::{example_copy, field, frames, until, Scratch};

#[test]
fn an_event_that_does_nothing_says_why_and_where() {
    if !crate::common::start("said::an_event_that_does_nothing_says_why_and_where", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("said");
    let root = tmp.join("proj");
    example_copy(&root);
    // Somebody in the house whose event names nobody and then leads to a map that isn't there; a sound that is none.
    let path = root.join("maps/house.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the house loads");
    let e = m.entities.first_mut().expect("the house holds something");
    e.name = "Teller".into();
    let actions = vec![Action::Emote { target: "nobody".into(), emotion: "happy".into(), seconds: 0.0, wait: false }, Action::Teleport { map: "nowhere".into(), spawn: "start".into() }];
    e.triggers = vec![Trigger { actions, ..Trigger::new(TriggerOn::Interact) }];
    let uid = e.uid;
    rustpg_engine::map::io::save(&m, &path).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let sound = project.db.sounds.first_mut().expect("a sound");
    std::fs::write(root.join("no-sound.ogg"), "no sound").unwrap();
    sound.file = "no-sound.ogg".into();
    let start = || StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() };
    let mut game = Game::new(project, start()).expect("the game starts");
    let mut other = Game::new(Project::load(&root).unwrap(), start()).expect("a second game");
    // Said on the thread that reads the sounds, kept by the game it was for.
    let of = |g: &Game, k: Kind| -> Vec<Line> { g.said().into_iter().filter(|l| l.kind == k).collect() };
    assert!(of(&game, Kind::Audio).iter().any(|l| l.text.contains("no-sound.ogg")), "{:?}", game.said());
    assert!(!of(&other, Kind::Audio).iter().any(|l| l.text.contains("no-sound.ogg")), "the second game has the sound");
    frames(&mut game, 20);
    game.clear_said();
    assert_eq!(field(&game, "said"), "-");
    // The event: nobody of that name, and no such map.
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(uid)), "the event runs");
    assert!(until(&mut game, 300, |g| !of(g, Kind::Game).is_empty()), "the missing map is said: {:?}", game.said());
    let events = of(&game, Kind::Events);
    assert_eq!(events.len(), 1, "{events:?}");
    let l = &events[0];
    assert_eq!((l.text.as_str(), l.place.map.as_str(), l.place.placed()), ("Show emotion: no character 'nobody'", "house", Some(uid)));
    assert_eq!(l.place.said(), "house, Teller");
    assert!(l.at > 0.0, "the play time: {}", l.at);
    assert!(of(&game, Kind::Game)[0].text.starts_with("cannot load map 'nowhere'"), "{:?}", game.said());
    assert_eq!(field(&game, "said"), "events:1,game:1");
    // A script's mistake says which function it was.
    std::fs::write(root.join("scripts/said_test.rhai"), "fn praise_nobody() { give_xp(\"nobody\", 5); }\nfn fails() { no_such_function(); }\n").unwrap();
    game.console_command("reload");
    game.run_script("fails");
    frames(&mut game, 2);
    let script = of(&game, Kind::Script);
    assert!(script.iter().any(|l| l.text.starts_with("error: calling fails(): ") && l.place.function == "fails"), "{script:?}");
    // The other game said nothing of it all.
    frames(&mut other, 2);
    assert!(of(&other, Kind::Events).is_empty() && of(&other, Kind::Script).is_empty(), "{:?}", other.said());
    // The log: its first line, what is said from then on, a panic's message (this process is the test's own).
    let log = tmp.join("log.txt");
    rustpg_engine::say::open_log(&log, "The example").unwrap();
    rustpg_engine::say::log_panics();
    game.console_command("emote(\"no one\", \"happy\")");
    assert!(until(&mut game, 300, |g| of(g, Kind::Events).len() == 2), "the console's event runs: {:?} {}", game.said(), game.status());
    let _ = std::panic::catch_unwind(|| panic!("on purpose"));
    let text = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "The example");
    assert!(lines.iter().any(|l| l.ends_with("house  [events] Show emotion: no character 'no one'")), "{text}");
    assert!(lines.last().is_some_and(|l| l.starts_with("[panic] thread ") && l.contains("said.rs:") && l.ends_with(": on purpose")), "{text}");
}
