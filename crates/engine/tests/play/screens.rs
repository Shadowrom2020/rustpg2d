//! What a player notices of the rules of the game's screens (`runtime/screens.rs`): the world's time stands under every
//! one (a timer, a move route, the clock, what a fight's rounds gave the world), and whoever is drawn on top gets the
//! keys and the mouse. Every screen's row is in `runtime/screens_tests.rs`; here they are opened and closed as a player does.

use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::menus::MenuEntry;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, inject_text, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room `scroom` (20 x 16 tiles of grass): the hero at 4,8, Kit standing at 4,4, Ansa at 4,12; with `goblin` one at 9,8 that
/// can't hurt anyone much and takes long to fall.
pub(crate) fn room(tmp: &Scratch, goblin: bool) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("scroom", 20, 16);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 16.0 * 32.0), grass);
    let mut people = vec![("guard_f", "kit", (4, 4)), ("guard_f", "ansa", (4, 12))];
    if goblin {
        people.push(("goblin", "Gob", (9, 8)));
        // (Who can't fight stays out of it.)
        people.push(("merchant_f", "mira", (12, 3)));
    }
    for (def, name, (x, y)) in people {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        e.behavior = Some(Behavior::Static);
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/scroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let text = "(version: 4, place: (map: \"scroom\", pos: (144.0, 272.0), facing: Right), clock: (day: 1, hour: 12.0))";
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    std::fs::write(root.join("scripts/screens_test.rhai"), SCRIPT).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut() {
        if c.id == "guard_f" {
            c.triggers.clear();
        } else if c.id == "goblin" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "scroom" && !g.fading()), "the test room: {}", game.status());
    frames(&mut game, 4);
    game
}

const SCRIPT: &str = r##"
fn t_timer() { timer_start("fuse", 1.0, #{ run: "t_boom" }); }
fn t_boom() { set_flag("boom", true); }
fn t_patrol() { move_route("kit", ["move right 3", "move left 3"], #{ repeat: true }); }
fn t_hop() { move_route("kit", ["jump 2,0", "wait 60"], #{ wait: false }); }
fn t_walk() { move_route("kit", ["move right 2"]); }
fn t_scene() {
    move_route("kit", ["move right 4"], #{ wait: false });
    say("Kit", "I'll be over there.");
    say("Kit", "Here I am.");
}
fn t_strolls() {
    move_route("kit", ["move right 8"], #{ wait: false });
    say("Kit", "I'm off to the well.");
    say("Kit", "Don't wait for me.");
    queue_set_var("t_said", 2);
}
fn t_waits() {
    say("Kit", "One moment.");
    move_route("kit", ["move left 3"]);
    say("Kit", "Back again.");
}
fn t_round() { move_route("mira", ["wait 4", "jump 0,2", "move right 1"], #{ wait: false }); }
fn t_sent() { move_route("mira", ["move right 2"]); say("Mira", "There."); }
fn t_talk_window() { window_open("t", "A window", [#{ button: "A line", run: "t_line" }]); }
fn t_line() { say("Kit", "A line of talk."); }
fn t_title() {
    say("Kit", "Welcome.");
    choice("Which one?", ["This", "That"], "t_pick");
    say("Kit", "So be it.");
}
fn t_title_waits() {
    set_var("t_step", 1);
    wait(1.0);
    queue_set_var("t_step", 2);
    say("Kit", "Still here?");
    wait(0.5);
    show_image("tilda_full");
    queue_set_var("t_step", 3);
}
fn t_title_skips() {
    teleport("house", "start");
    move_route("player", ["move up 2"]);
    walk_to("player", 3, 3);
    sleep(8);
    start_combat();
    open_shop("nobody");
    queue_set_var("t_step", 5);
    wait(0.3);
    cutscene("t_title_scene");
    queue_set_var("t_step", 9);
}
fn t_title_scene() { teleport("village", "start"); short_rest(); wait(0.2); }
fn t_title_after() { queue_set_var("t_after", 1); }
fn t_window() {
    window_open("t", "A window", [#{ button: "A number", run: "t_number" }, #{ button: "The credits", run: "t_credits" }, #{ button: "A picture", run: "t_picture" }]);
}
fn t_number() { input_number("How many?", "t_n", 0, 9); }
fn t_credits() { scroll_text("# The credits\nA line\nAnother line", #{ speed: 10 }); }
fn t_picture() { show_image("tilda_full"); }
"##;

pub(crate) fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// A click of the left button at screen point `pos`; the pointer stays there.
fn click(game: &mut Game, pos: Vec2) {
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 2);
}

/// Whether the window of the status field `name` is closed.
fn closed(game: &Game, name: &str) -> bool {
    field(game, name).trim_start_matches('{').starts_with("closed")
}

/// Where Kit stands, in tiles with their fractions.
fn kit(game: &Game) -> Vec2 {
    game.named_entity_feet("kit").expect("Kit")
}

#[test]
fn a_timer_and_the_clock_wait_while_a_window_is_open() {
    if !crate::common::start("screens::a_timer_and_the_clock_wait_while_a_window_is_open", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-timer");
    let mut game = room(&tmp, false);
    game.console_command("call t_timer");
    frames(&mut game, 6);
    // The inventory, the journal and the map, each open for two seconds: twice what the timer has.
    for (key, open) in [(KeyCode::C, "window"), (KeyCode::J, "journal"), (KeyCode::M, "worldmap")] {
        press(&mut game, key);
        assert!(!closed(&game, open), "{open} opens: {}", game.status());
        let was = (field(&game, "timers"), field(&game, "clock"), game.world.clock.play_clock);
        assert!(was.0.contains("fuse:0."), "the timer runs: {}", was.0);
        frames(&mut game, 120);
        assert_eq!((field(&game, "timers"), field(&game, "clock"), game.world.clock.play_clock), was, "nothing runs out under {open}");
        press(&mut game, KeyCode::Escape);
        assert!(closed(&game, open), "{open} closes: {}", game.status());
    }
    assert!(!game.world.flag("boom"));
    // Closed, it goes on and runs out.
    assert!(until(&mut game, 70, |g| g.world.flag("boom")), "the timer runs out in play: {}", field(&game, "timers"));
}

#[test]
fn a_move_route_stands_under_the_map_and_ends_its_step_under_the_inventory() {
    if !crate::common::start("screens::a_move_route_stands_under_the_map_and_ends_its_step_under_the_inventory", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-route");
    let mut game = room(&tmp, false);
    game.console_command("call t_patrol");
    let start = kit(&game);
    assert!(until(&mut game, 120, |g| kit(g).x > start.x + 0.3), "Kit walks");
    // The map stops her where she is.
    press(&mut game, KeyCode::M);
    let at = kit(&game);
    let route = field(&game, "routes");
    frames(&mut game, 120);
    assert_eq!((kit(&game), field(&game, "routes")), (at, route), "Kit stands under the map");
    press(&mut game, KeyCode::M);
    assert!(until(&mut game, 60, |g| kit(g) != at), "and walks on after it");
    // Under the inventory she ends the step she is on, then stands.
    press(&mut game, KeyCode::C);
    frames(&mut game, 60);
    let at = kit(&game);
    frames(&mut game, 120);
    assert_eq!(kit(&game), at, "no new step under the inventory");
    // An event begun meanwhile (a thing used there) plays: the window takes no key until it is over, so its walk isn't held.
    game.console_command("call t_walk");
    frames(&mut game, 2);
    press(&mut game, KeyCode::Escape);
    assert!(!closed(&game, "window"), "the window waits for the event: {}", game.status());
    assert!(until(&mut game, 300, |g| !g.status().contains("move right 2")), "the event's walk ends: {}", field(&game, "routes"));
    // (The patrol took a step of its own as the event began: two or three.)
    assert!(kit(&game).x - at.x > 1.9, "two tiles on: {:?} from {at:?}", kit(&game));
    frames(&mut game, 3);
    press(&mut game, KeyCode::Escape);
    assert!(closed(&game, "window"), "and the window closes again");
    // Who is in the air when a window opens lands.
    let at = kit(&game);
    game.console_command("call t_hop");
    assert!(until(&mut game, 30, |g| kit(g).x > at.x + 0.2), "Kit jumps");
    press(&mut game, KeyCode::C);
    frames(&mut game, 60);
    assert!((kit(&game).x - at.x - 2.0).abs() < 0.1, "she lands under the window: {:?} from {at:?}", kit(&game));
}

#[test]
fn a_fights_rounds_time_waits_under_a_window() {
    if !crate::common::start("screens::a_fights_rounds_time_waits_under_a_window", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-fight");
    let mut game = room(&tmp, true);
    let owed = |g: &Game| field(g, "clock").split_once('+').and_then(|(_, s)| s.trim_end_matches('s').parse::<f32>().ok()).unwrap_or(0.0);
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| g.heros_turn()), "the hero's turn: {}", field(&game, "combat"));
    // Turns end until a round has: it gives the world six seconds, played out a frame at a time.
    for _ in 0..4 {
        if owed(&game) > 1.0 {
            break;
        }
        game.turn_command("end");
        until(&mut game, 900, |g| owed(g) > 1.0 || g.heros_turn());
    }
    assert!(owed(&game) > 1.0, "a round gave its six seconds: {}", field(&game, "clock"));
    assert!(until(&mut game, 300, |g| g.heros_turn()), "the hero's turn again: {}", field(&game, "combat"));
    press(&mut game, KeyCode::C);
    assert!(!closed(&game, "window"), "the inventory opens in the hero's turn: {}", game.status());
    let was = field(&game, "clock");
    assert!(owed(&game) > 0.2, "some of it is left: {was}");
    frames(&mut game, 200);
    assert_eq!(field(&game, "clock"), was, "none of it is used up under the window");
    press(&mut game, KeyCode::Escape);
    let left = owed(&game);
    assert!(until(&mut game, 60, |g| owed(g) < left), "and it is played out after it: {}", field(&game, "clock"));
}

#[test]
fn what_a_scripts_window_opens_lies_over_it_and_takes_keys_and_mouse() {
    if !crate::common::start("screens::what_a_scripts_window_opens_lies_over_it_and_takes_keys_and_mouse", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-top");
    let mut game = room(&tmp, false);
    // (A click beside a script's window closes it, when it is the topmost.)
    let beside = Vec2::new(6.0, 6.0);
    let script = |g: &Game| field(g, "script_window");
    game.console_command("call t_window");
    frames(&mut game, 3);
    let open = script(&game);
    assert!(open.starts_with("t["), "the window opens: {open}");

    // A number is asked over it: Up counts, and neither key nor click reaches the window.
    press(&mut game, KeyCode::Enter);
    assert_eq!(field(&game, "input"), "number:t_n=0");
    press(&mut game, KeyCode::Up);
    press(&mut game, KeyCode::Up);
    assert_eq!((field(&game, "input"), script(&game)), ("number:t_n=2".into(), open.clone()), "Up counts the number, the window's choice stays");
    click(&mut game, beside);
    assert_eq!((field(&game, "input"), script(&game)), ("number:t_n=2".into(), open.clone()), "a click beside both closes nothing");
    press(&mut game, KeyCode::Enter);
    assert_eq!((field(&game, "input"), script(&game), game.world.var("t_n")), ("-".into(), open, 2), "answered, the window is there again");

    // The credits roll over it: a click leaves both, Esc skips them alone.
    press(&mut game, KeyCode::Down);
    let open = script(&game);
    press(&mut game, KeyCode::Enter);
    assert_ne!(field(&game, "scroll"), "-");
    click(&mut game, beside);
    assert!(field(&game, "scroll") != "-" && script(&game) == open, "a click closes nothing: {}", script(&game));
    press(&mut game, KeyCode::Escape);
    assert_eq!((field(&game, "scroll"), script(&game)), ("-".into(), open), "Esc skips the credits, the window stays");

    // A picture over it: a click closes the picture alone; the next one beside the window closes that.
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::Enter);
    let open = script(&game);
    assert!(field(&game, "image").starts_with("tilda_full:wait"), "{}", field(&game, "image"));
    click(&mut game, beside);
    assert_eq!((field(&game, "image"), script(&game)), ("-".into(), open), "the click closes the picture");
    click(&mut game, beside);
    assert_eq!(script(&game), "-", "now the window is on top");
}

#[test]
fn whom_a_scene_sends_walks_on_while_its_line_is_read_and_a_patrol_stands() {
    if !crate::common::start("screens::whom_a_scene_sends_walks_on_while_its_line_is_read_and_a_patrol_stands", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-scene");
    let mut game = room(&tmp, false);
    let ansa = |g: &Game| g.named_entity_feet("ansa").expect("Ansa");
    // Ansa's patrol is another event's, over long ago.
    game.console_command("move_route(\"ansa\", [\"move right 3\", \"move left 3\"], #{ repeat: true })");
    let start = ansa(&game);
    assert!(until(&mut game, 120, |g| ansa(g).x > start.x + 0.3), "Ansa walks: {}", field(&game, "routes"));
    let from = kit(&game);
    game.console_command("call t_scene");
    // (She ends the step she is on.)
    frames(&mut game, 60);
    assert!(field(&game, "dialog") != "false", "the line is read: {}", game.status());
    let stood = ansa(&game);
    let clock = field(&game, "clock");
    assert!(until(&mut game, 400, |g| kit(g).x > from.x + 3.99), "Kit gets there while her line is read: {:?} from {from:?}", kit(&game));
    assert_eq!((ansa(&game), field(&game, "clock")), (stood, clock), "Ansa and the clock stand");
    // Read, the scene goes on; over, Ansa walks again.
    for _ in 0..4 {
        press(&mut game, KeyCode::E);
    }
    assert!(until(&mut game, 120, |g| ansa(g) != stood), "Ansa walks on after it: {}", game.status());
}

/// The screen into `RUSTPG_SCENE_SHOT` as `name.png`, when it is set.
fn shot(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_SCENE_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        crate::common::picture().export_png(&std::path::Path::new(&dir).join(format!("{name}.png")).to_string_lossy());
    }
}

/// A scene sends Kit on a route it doesn't wait for and says two lines: both are read while she walks, the clock stands. (Until
/// 0.45 the second line waited for the end of her walk.)
#[test]
fn a_scenes_next_line_doesnt_wait_for_a_route_it_doesnt_wait_for() {
    if !crate::common::start("screens::a_scenes_next_line_doesnt_wait_for_a_route_it_doesnt_wait_for", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-strolls");
    let mut game = room(&tmp, false);
    let (from, clock) = (kit(&game), field(&game, "clock"));
    let line = |g: &Game, text: &str| g.status().contains(&format!("dialog_text=\"{text}"));
    game.console_command("call t_strolls");
    assert!(until(&mut game, 90, |g| kit(g).x > from.x + 1.0 && line(g, "I'm off")), "she walks under the first line: {}", game.status());
    shot("scene-route-line1");
    press(&mut game, KeyCode::E); // (the whole line)
    press(&mut game, KeyCode::E);
    frames(&mut game, 20);
    let at = kit(&game);
    assert!(line(&game, "Don't wait") && at.x < from.x + 7.0, "the second line while she still walks: {at:?} from {from:?}, {}", game.status());
    frames(&mut game, 30);
    assert!(kit(&game).x > at.x + 0.3, "and she walks on under it: {:?}", kit(&game));
    shot("scene-route-line2");
    assert_eq!(field(&game, "clock"), clock, "the clock stands");
    press(&mut game, KeyCode::E);
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 10, |g| g.world.var("t_said") == 2) && kit(&game).x < from.x + 7.9, "the scene is over before she is there: {:?}", kit(&game));
    assert!(until(&mut game, 400, |g| kit(g).x > from.x + 7.99), "she gets there: {:?}", kit(&game));
}

/// The scene that does wait: its second line comes when she has arrived.
#[test]
fn a_scenes_next_line_waits_for_a_route_it_waits_for() {
    if !crate::common::start("screens::a_scenes_next_line_waits_for_a_route_it_waits_for", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-waits");
    let mut game = room(&tmp, false);
    let from = kit(&game);
    game.console_command("call t_waits");
    assert!(until(&mut game, 30, |g| field(g, "dialog") == "true"), "the first line: {}", game.status());
    press(&mut game, KeyCode::E);
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 60, |g| kit(g).x < from.x - 0.5), "she walks: {:?}", kit(&game));
    shot("scene-waiting-walk");
    let mut walked = 0;
    while kit(&game).x > from.x - 2.9 && walked < 400 {
        assert_eq!(field(&game, "dialog"), "false", "no line while she walks: {:?}", kit(&game));
        frames(&mut game, 1);
        walked += 1;
    }
    assert!(until(&mut game, 60, |g| g.status().contains("dialog_text=\"Back again")), "the second line once she is there: {}", game.status());
    assert!((from.x - kit(&game).x - 3.0).abs() < 0.05, "{:?} from {from:?}", kit(&game));
    shot("scene-waiting-line2");
}

/// In a fight a route's waits and jumps are played in the time the rounds give the world, as its steps are: in a turn that takes
/// the player long nothing of it goes on. (Until 0.45 the waits ran and the jumps were made in the frame's time.)
#[test]
fn a_routes_waits_and_jumps_take_the_rounds_time_in_a_fight() {
    if !crate::common::start("screens::a_routes_waits_and_jumps_take_the_rounds_time_in_a_fight", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-fight-route");
    let mut game = room(&tmp, true);
    let mira = |g: &Game| g.named_entity_feet("mira").expect("Mira");
    let from = mira(&game);
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| g.heros_turn()), "the hero's turn: {}", field(&game, "combat"));
    let _ = game.turn_command("fast on");
    game.console_command("call t_round");
    frames(&mut game, 10);
    assert!(game.status().contains("mira:1/3:wait"), "she waits: {}", field(&game, "routes"));
    // Ten seconds of thinking about the turn: more than her wait.
    frames(&mut game, 600);
    assert!(game.status().contains("mira:1/3:wait") && mira(&game) == from, "her wait stands with the world: {} {:?}", field(&game, "routes"), mira(&game));
    shot("fight-route-waits");
    // The round over, its six seconds go by: four of waiting, the jump, the step.
    game.turn_command("end");
    let hour = game.world.clock.hour;
    assert!(until(&mut game, 1500, |g| mira(g).y > from.y + 1.9), "she jumps in the round's time: {} {:?}", field(&game, "routes"), mira(&game));
    let secs = (game.world.clock.hour - hour) * 3600.0;
    assert!(secs > 3.9, "after her wait: {secs} s of the world");
    shot("fight-route-jumped");
    // (Her step ends within these six seconds, or in the next round's.)
    for _ in 0..3 {
        if (mira(&game).x - from.x - 1.0).abs() < 0.05 {
            break;
        }
        until(&mut game, 1500, |g| g.heros_turn());
        game.turn_command("end");
        frames(&mut game, 400);
    }
    assert!((mira(&game) - from - Vec2::new(1.0, 2.0)).length() < 0.1, "and steps on: {:?} from {from:?}", mira(&game));
}

#[test]
fn whom_an_event_sends_gets_there_in_a_fight() {
    if !crate::common::start("screens::whom_an_event_sends_gets_there_in_a_fight", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-sent");
    let mut game = room(&tmp, true);
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| g.heros_turn()), "the hero's turn: {}", field(&game, "combat"));
    assert!(field(&game, "clock").ends_with("+0.0s"), "no round has given the world time: {}", field(&game, "clock"));
    let mira = |g: &Game| g.named_entity_feet("mira").expect("Mira");
    let from = mira(&game);
    assert!(!field(&game, "combat").contains("mira"), "she is not in the fight");
    game.console_command("call t_sent");
    assert!(until(&mut game, 400, |g| field(g, "dialog") == "true"), "the event waits for her, who gets there: {:?} from {from:?}, {}", mira(&game), field(&game, "routes"));
    assert!((mira(&game).x - from.x - 2.0).abs() < 0.1, "two tiles on: {:?} from {from:?}", mira(&game));
    press(&mut game, KeyCode::E);
    press(&mut game, KeyCode::E);
    assert!(game.heros_turn(), "and the hero's turn goes on");
}

#[test]
fn a_dialog_lies_over_the_window_or_the_title_that_opened_it() {
    if !crate::common::start("screens::a_dialog_lies_over_the_window_or_the_title_that_opened_it", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-talk");
    let mut game = room(&tmp, false);
    let script = |g: &Game| field(g, "script_window");
    game.console_command("call t_talk_window");
    frames(&mut game, 3);
    let open = script(&game);
    press(&mut game, KeyCode::Enter);
    let talks = |g: &Game| field(g, "dialog") != "false";
    assert!(talks(&game), "the button says a line: {}", game.status());
    for _ in 0..2 {
        assert_eq!(script(&game), open, "the window waits under it");
        press(&mut game, KeyCode::Enter);
    }
    assert!(!talks(&game) && script(&game) == open, "read, the window is there again: {}", game.status());
    drop(game);

    // An entry of the title screen: a line, a question, a line; read and answered over the menu, which is there again after.
    let root = tmp.join("proj");
    let mut project = Project::load(&root).expect("the example loads");
    project.config.title.entries = vec![MenuEntry::Custom { label: "A word".into(), function: "t_title".into(), detail: String::new() }, MenuEntry::NewGame];
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    let menu = field(&game, "menu");
    press(&mut game, KeyCode::Up);
    press(&mut game, KeyCode::Up);
    press(&mut game, KeyCode::Enter);
    assert!(talks(&game), "the entry's line: {}", game.status());
    press(&mut game, KeyCode::Enter); // (the whole line)
    press(&mut game, KeyCode::Enter);
    assert!(talks(&game), "then the question");
    press(&mut game, KeyCode::Enter);
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::Enter);
    assert_eq!(game.world.var("t_pick"), 1, "answered over the title: {}", game.status());
    press(&mut game, KeyCode::Enter);
    press(&mut game, KeyCode::Enter);
    assert!(!talks(&game) && field(&game, "menu") == menu, "and the title's menu is there: {}", game.status());
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::Enter);
    assert_ne!(field(&game, "creator"), "None", "which takes the keys again (New game opens the creator)");
}

/// An event of a title screen's entry goes on after a *Wait* and after what lay over the title, its dialogs read there; a new
/// game begun while one waits is without it.
#[test]
fn an_event_on_the_title_goes_on_after_a_wait() {
    if !crate::common::start("screens::an_event_on_the_title_goes_on_after_a_wait", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-title-wait");
    drop(room(&tmp, false));
    let mut project = Project::load(&tmp.join("proj")).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_building.enabled = false;
    project.config.title.entries = vec![MenuEntry::Custom { label: "Wait".into(), function: "t_title_waits".into(), detail: String::new() }, MenuEntry::NewGame];
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    let menu = field(&game, "menu");
    let step = |g: &Game| g.world.var("t_step");
    let first = |g: &mut Game| {
        for _ in 0..3 {
            if !field(g, "menu_rows").contains(">Wait") {
                press(g, KeyCode::Up);
            }
        }
        press(g, KeyCode::Enter);
    };
    first(&mut game);
    assert!(step(&game) == 1, "it waits: {}", game.status());
    frames(&mut game, 45);
    assert_eq!(step(&game), 1, "for its whole second");
    frames(&mut game, 20);
    let talks = |g: &Game| field(g, "dialog") != "false";
    assert!(step(&game) == 2 && talks(&game), "then it goes on, with a line over the title: {}", game.status());
    press(&mut game, KeyCode::Enter); // (the whole line)
    press(&mut game, KeyCode::Enter);
    assert!(!talks(&game) && step(&game) == 2);
    frames(&mut game, 40);
    assert!(step(&game) == 2 && field(&game, "image") != "-", "a picture over the title: {}", game.status());
    press(&mut game, KeyCode::Enter);
    assert!(until(&mut game, 60, |g| step(g) == 3), "closed, the event goes on: {}", game.status());
    assert_eq!(field(&game, "menu"), menu, "the title's menu is there all the while");
    // Another one waits when the new game begins: nothing of it comes along.
    first(&mut game);
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::Enter);
    assert!(until(&mut game, 200, |g| field(g, "menu") == "-" && !g.fading()), "a new game: {}", game.status());
    frames(&mut game, 90);
    assert_eq!(step(&game), 0, "{}", game.status());
}

/// What the title screen can't play (a *Teleport*, a move route waited for, a night's sleep, a fight) is skipped and said, on
/// its own, in a cut-scene and beside the event; the event goes on, and an entry chosen after it plays.
#[test]
fn an_event_on_the_title_goes_on_past_what_it_cant_play() {
    if !crate::common::start("screens::an_event_on_the_title_goes_on_past_what_it_cant_play", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-title-skips");
    drop(room(&tmp, false));
    let mut project = Project::load(&tmp.join("proj")).expect("the example loads");
    let entry = |label: &str, function: &str| MenuEntry::Custom { label: label.into(), function: function.into(), detail: String::new() };
    project.config.title.entries = vec![entry("Skips", "t_title_skips"), entry("After", "t_title_after"), MenuEntry::NewGame];
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    let (menu, map) = (field(&game, "menu"), field(&game, "map"));
    let choose = |g: &mut Game, label: &str| {
        for _ in 0..3 {
            if !g.status().contains(&format!("\">{label}\"")) {
                press(g, KeyCode::Down);
            }
        }
        press(g, KeyCode::Enter);
    };
    choose(&mut game, "Skips");
    assert!(until(&mut game, 240, |g| g.world.var("t_step") == 9), "it goes on to its end: {} {}", game.world.var("t_step"), game.status());
    assert_eq!((field(&game, "menu"), field(&game, "map")), (menu, map), "the title stands");
    let said: Vec<String> = game.said().into_iter().map(|l| l.text).filter(|t| t.contains("the title screen can't play")).collect();
    for name in ["Teleport", "Move route", "Walk to tile", "Sleep", "Start fight", "Open shop", "Short rest"] {
        assert!(said.iter().any(|t| t.starts_with(&format!("{name}: "))), "{name}: {said:?}");
    }
    choose(&mut game, "After");
    frames(&mut game, 5);
    assert_eq!(game.world.var("t_after"), 1, "the entry after it plays: {}", game.status());
}

/// The name a new save is offered is marked: what is typed takes its place, Backspace takes it away whole, Right keeps it.
#[test]
fn typing_a_saves_name_replaces_the_one_offered() {
    if !crate::common::start("screens::typing_a_saves_name_replaces_the_one_offered", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("screens-save-name");
    let mut game = room(&tmp, false);
    let saves = tmp.join("proj/saves");
    // (Opens the name page: the pause menu, Save game, New save.)
    let ask = |g: &mut Game| {
        press(g, KeyCode::Escape);
        for (row, page) in [("Save game", "save"), ("+ New save", "name")] {
            for _ in 0..12 {
                if !g.status().contains(&format!("\">{row}")) {
                    press(g, KeyCode::Down);
                }
            }
            press(g, KeyCode::Enter);
            assert_eq!(field(g, "menu"), page, "{row}: {}", g.status());
        }
    };
    let typed = |g: &mut Game, text: &str| {
        inject_text(text);
        frames(g, 1);
    };
    let saved = |g: &mut Game, name: &str| {
        press(g, KeyCode::Enter);
        g.finish_writes();
        assert!(saves.join(format!("{name}.ron")).is_file(), "saved as {name:?}: {}", g.status());
        frames(g, 10);
    };
    // As offered.
    ask(&mut game);
    saved(&mut game, "Save 1");
    // Typed over, the letters after the first added; Backspace takes one.
    ask(&mut game);
    typed(&mut game, "Bridgex");
    press(&mut game, KeyCode::Backspace);
    saved(&mut game, "Bridge");
    // Kept with Right and typed on.
    ask(&mut game);
    press(&mut game, KeyCode::Right);
    typed(&mut game, " b");
    saved(&mut game, "Save 2 b");
    // Backspace on the marked name empties it: no name, no save.
    ask(&mut game);
    press(&mut game, KeyCode::Backspace);
    press(&mut game, KeyCode::Enter);
    assert_eq!(field(&game, "menu"), "name", "it asks for a name: {}", game.status());
    typed(&mut game, "x");
    saved(&mut game, "x");
}
