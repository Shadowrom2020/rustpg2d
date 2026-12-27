//! A home of the player's own (`runtime/housing.rs`): bought from an event, named in the window that asks for a text, its door
//! unlocked; furniture placed in it, used, picked up, refused where there is no room; and all of it there again when the save
//! is loaded in a game started anew.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::Action;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject_text;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, event, list, press, put, run};

const SCRIPT: &str = r#"
fn t_buy() {
    if !take_money(500) { set_var("t_poor", 1); return; }
    set_home("homeroom", true);
    set_text("t_house", "Home");
    input_text("What will you call it?", "t_house", 12);
}
"#;

/// Uses furniture `item` on tile `x`, `y` looking `way`: what the game said about it.
fn place(g: &mut Game, x: i32, y: i32, way: &str, item: &str) -> String {
    run(g, &format!(r#"place("player", {x}, {y})"#), 3);
    run(g, &format!(r#"face("player", "{way}")"#), 3);
    g.item_command("use", item);
    frames(g, 3);
    field(g, "furniture")
}

/// E, then the answer `k` of the question the furniture asks.
fn answer(g: &mut Game, k: usize) {
    press(g, KeyCode::E);
    // (Time for the line to be written out.)
    assert!(until(g, 60, |g| field(g, "dialog") == "true"), "it asks: {}", g.status());
    frames(g, 40);
    for _ in 0..k {
        press(g, KeyCode::Down);
    }
    press(g, KeyCode::E);
    frames(g, 10);
}

#[test]
fn a_home_is_bought_named_furnished_and_there_again() {
    if !crate::common::start("own_home::a_home_is_bought_named_furnished_and_there_again", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("own_home");
    let mut game = testroom::open(
        &tmp,
        "homeroom",
        24,
        (6, 6),
        |m| {
            put(m, EntityKind::Prop, "front_door", "door", 18, 6);
            event(m, "buy", vec![Action::RunScript { function: "t_buy".into() }]);
        },
        |p| {
            p.config.day_minutes = 0.0;
            // (A door with a lock, whatever the example's is.)
            let lock = p.db.prop("locked_chest").unwrap().lock.clone();
            p.db.props.iter_mut().find(|d| d.id == "front_door").unwrap().lock = lock;
            std::fs::write(p.root.join("scripts/t_home.rhai"), SCRIPT).unwrap();
        },
    );
    let g = &mut game;
    for item in ["furn_chest", "furn_small_table", "furn_flower_pot", "furn_rug"] {
        g.world.give_item(item, 1);
    }
    g.world.give_item("furn_small_table", 1);

    // Not a home yet: furniture stays in the bag. Without the money it stays someone else's.
    assert_eq!(place(g, 6, 6, "right", "furn_chest"), "[]");
    assert!(field(g, "toasts").contains("Furniture") || g.status().contains("Furniture goes in your home."), "{}", g.status());
    assert_eq!(ask(g, r#"item_count("furn_chest")"#), "1");
    ask(g, "take_money(money())");
    run(g, r#"emit("buy")"#, 5);
    assert_eq!((g.world.var("t_poor"), ask(g, r#"is_home("homeroom")"#).as_str()), (1, "false"));

    // Bought: five gold go, the window asks for a name; what is typed and taken away counts, up to its length.
    ask(g, "give_money(620)");
    run(g, r#"emit("buy")"#, 5);
    assert_eq!((ask(g, "money()").as_str(), list(g, "homes")), ("120", vec!["homeroom".to_string()]));
    assert_eq!(field(g, "input"), r#"text:t_house="Home""#);
    for _ in 0..4 {
        press(g, KeyCode::Backspace);
    }
    inject_text("Rosehill Farmhouse");
    frames(g, 2);
    press(g, KeyCode::Enter);
    frames(g, 3);
    assert_eq!((field(g, "input").as_str(), g.world.text("t_house")), ("-", "Rosehill Far"), "twelve letters");
    // Its door is locked and is unlocked.
    assert_eq!(ask(g, r#"is_locked("door")"#), "true");
    run(g, r#"set_locked("door", false)"#, 5);
    assert_eq!(ask(g, r#"is_locked("door")"#), "false");

    // The chest stands on the tile in front, out of the bag; nothing goes on top of it, a rug under one's feet does.
    assert_eq!(place(g, 6, 6, "right", "furn_chest"), r#"["homeroom:chest@7,6"]"#);
    assert_eq!(ask(g, r#"item_count("furn_chest")"#), "0");
    assert_eq!(place(g, 6, 6, "right", "furn_small_table"), r#"["homeroom:chest@7,6"]"#, "no room there");
    assert_eq!(ask(g, r#"item_count("furn_small_table")"#), "2");
    place(g, 9, 8, "down", "furn_small_table");
    place(g, 10, 8, "down", "furn_small_table");
    // (A table is as wide as its tile: one right below the feet touches them, and one beside another touches that.)
    place(g, 10, 3, "right", "furn_rug");
    place(g, 14, 9, "left", "furn_flower_pot");
    let all = ["homeroom:chest@7,6", "homeroom:small_table@9,9", "homeroom:small_table@10,9", "homeroom:rug_small@11,3", "homeroom:flower_pot@13,9"];
    assert_eq!(list(g, "furniture"), all);

    // The table is picked up again: "Pick up the …?", its first answer.
    run(g, r#"place("player", 9, 8)"#, 3);
    run(g, r#"face("player", "down")"#, 3);
    answer(g, 0);
    assert_eq!((list(g, "furniture").len(), ask(g, r#"item_count("furn_small_table")"#).as_str()), (4, "1"), "{}", g.status());
    // The chest is a chest: *Use* opens it; with something in it, it isn't picked up.
    run(g, r#"place("player", 6, 6)"#, 3);
    run(g, r#"face("player", "right")"#, 3);
    answer(g, 0);
    assert!(until(g, 40, |g| list(g, "props").contains(&"chest:open@7,6".to_string())), "{}", g.status());
    press(g, KeyCode::Escape);
    frames(g, 3);
    let uid = g.world.maps.furniture["homeroom"][0].uid;
    g.world.maps.containers.get_mut("homeroom").and_then(|m| m.get_mut(&uid)).expect("it was opened").add("apple", 2);
    answer(g, 1);
    assert_eq!(list(g, "furniture").len(), 4, "it isn't empty: {}", g.status());

    // Saved, and loaded in a game started anew.
    press(g, KeyCode::F5);
    let root = tmp.join("proj");
    let save = root.join("saves/quick.ron");
    assert!(until(g, 200, |_| save.exists()), "saved: {:?}", std::fs::read_dir(root.join("saves")).map(|d| d.flatten().map(|f| f.path()).collect::<Vec<_>>()));
    frames(g, 20);
    let before = (list(g, "homes"), list(g, "furniture"), list(g, "props"));
    drop(game);
    let mut p = Project::load(&root).expect("the project loads");
    p.config.creation.enabled = false;
    let lock = p.db.prop("locked_chest").unwrap().lock.clone();
    p.db.props.iter_mut().find(|d| d.id == "front_door").unwrap().lock = lock;
    let mut game = Game::new(p, StartOptions { load: Some(save), title: false, dev: true, ..Default::default() }).expect("the game starts");
    let g = &mut game;
    assert!(until(g, 300, |g| field(g, "map") == "homeroom" && !g.fading()), "{}", g.status());
    frames(g, 5);
    assert_eq!((list(g, "homes"), list(g, "furniture"), list(g, "props")), before);
    assert_eq!(ask(g, r#"is_locked("door")"#), "false");
    assert_eq!(g.world.text("t_house"), "Rosehill Far");
    // What was put in the chest is in it; emptied, it goes back into the bag.
    let inside = g.world.maps.containers["homeroom"][&uid].count("apple");
    assert_eq!(inside, 2);
    g.world.maps.containers.get_mut("homeroom").unwrap().get_mut(&uid).unwrap().remove("apple", 2);
    run(g, r#"place("player", 6, 6)"#, 3);
    run(g, r#"face("player", "right")"#, 3);
    answer(g, 1);
    assert_eq!((list(g, "furniture").len(), ask(g, r#"item_count("furn_chest")"#).as_str()), (3, "1"), "{}", g.status());
}
