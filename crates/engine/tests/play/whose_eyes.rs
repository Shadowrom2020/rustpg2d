//! Whose eyes the screen shows (`runtime/turns/eyes.rs`): in a fight those of the one of the party whose turn it is. In a dark room a hero
//! without darkvision, a member with it, one without and a foe that never comes: the picture is bright on the turn of the one who sees
//! in the dark and dark on the others', a blinded one's small circle is there on its own turn alone, and on the foe's turn the eyes stay
//! those of the one who acted last. The walls inside a building are cut away for the same one. Outside fights they are those of the one walked.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::map::LightMode;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::StatBlock;

use crate::common::{field, frames, picture, see_every_frame, until, Scratch};
use crate::testroom::{hit_points, open, put, run, FOE, FRIEND};

/// The definition of the friend who sees in the dark.
const SEER: &str = "t_seer";

/// The hero at 5,6, Seer (darkvision 60 ft) and Plain (none) beside him, a foe rooted to its place five tiles off: initiative in this order.
fn room(tmp: &Scratch) -> Game {
    let game = open(
        tmp,
        "darkroom",
        16,
        (5, 6),
        |m| {
            (m.lighting.mode, m.lighting.darkness) = (LightMode::Dark, 1.0);
            put(m, EntityKind::Character, SEER, "Seer", 5, 4);
            put(m, EntityKind::Character, FRIEND, "Plain", 5, 8);
            put(m, EntityKind::Character, FOE, "Foe", 10, 6);
        },
        |p| {
            let mut seer = p.db.character(FRIEND).unwrap().clone();
            seer.id = SEER.into();
            p.db.characters.push(seer);
            for (id, initiative, dark) in [(SEER, 40, 60), (FRIEND, 20, 0), (FOE, -60, 0)] {
                let c = p.db.characters.iter_mut().find(|c| c.id == id).unwrap();
                c.behavior = Behavior::Static;
                let s = c.stats.get_or_insert_with(StatBlock::default);
                (s.initiative, s.darkvision_ft, s.senses) = (Some(initiative), dark, String::new());
                if id == FOE {
                    (s.speed_ft, s.attacks) = (1, Vec::new());
                }
            }
        },
    );
    let mut game = game;
    hit_points(&mut game, 5000, 5000);
    game.world.person.own.darkvision_ft = 0;
    game.world.person.race = String::new();
    run(&mut game, r#"join_party("Seer"); join_party("Plain")"#, 10);
    game
}

fn turn_of(g: &mut Game, who: &str) {
    for _ in 0..5 {
        if until(g, 1500, |g| ["player", "Seer", "Plain"].contains(&whose(g).as_str())) && whose(g) == who {
            frames(g, 12);
            return;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    panic!("{who}'s turn: {}", field(g, "combat"));
}

fn whose(g: &Game) -> String {
    field(g, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

/// The mean brightness (0..255) of the middle of the screen's left half: the room's grass, no window over it.
fn light() -> f64 {
    let p = picture();
    let (w, h) = (p.width as usize, p.height as usize);
    let mut sum = (0.0, 0.0);
    for y in h * 2 / 5..h * 3 / 5 {
        for x in w / 5..w * 2 / 5 {
            let k = (y * w + x) * 4;
            sum = (sum.0 + p.bytes[k..k + 3].iter().map(|b| *b as f64).sum::<f64>() / 3.0, sum.1 + 1.0);
        }
    }
    sum.0 / sum.1
}

#[test]
fn in_a_fight_the_screen_shows_what_the_one_whose_turn_it_is_sees() {
    if !crate::common::start("whose_eyes::in_a_fight_the_screen_shows_what_the_one_whose_turn_it_is_sees", 960, 540, 1.0 / 20.0) {
        return;
    }
    see_every_frame();
    let tmp = Scratch::new("whose_eyes");
    let mut game = room(&tmp);
    let g = &mut game;
    assert_eq!(field(g, "eyes"), "player", "outside a fight the hero's");
    assert_eq!(g.turn_command("start"), "fight");
    turn_of(g, "Seer");
    let bright = light();
    assert_eq!(field(g, "eyes"), "Seer:darkvision", "{}", field(g, "combat"));
    assert!(field(g, "sight").starts_with("Foe:dim:"), "{}", field(g, "sight"));
    turn_of(g, "Plain");
    let dark = light();
    assert_eq!(field(g, "eyes"), "Plain");
    assert_eq!(field(g, "sight"), "Foe:unseen:dark");
    turn_of(g, "player");
    let mine = light();
    assert_eq!(field(g, "eyes"), "player");
    assert_eq!(field(g, "sight"), "Foe:unseen:dark");
    assert!(bright > dark * 1.5 && bright > mine * 1.5, "the picture on the turn of Seer {bright}, Plain {dark}, the hero {mine}");
    // The picture goes over by and by, not at once.
    turn_of(g, "Plain");
    until(g, 200, |_| true);
    while whose(g) != "Seer" {
        g.turn_command("end");
        until(g, 1500, |g| ["player", "Seer", "Plain"].contains(&whose(g).as_str()));
    }
    frames(g, 1);
    let first = light();
    frames(g, 12);
    assert!(light() > first + 1.0, "{first} -> {}", light());
}

#[test]
fn blindness_darkens_the_screen_on_the_blinded_ones_turn_alone() {
    if !crate::common::start("whose_eyes::blindness_darkens_the_screen_on_the_blinded_ones_turn_alone", 960, 540, 1.0 / 20.0) {
        return;
    }
    see_every_frame();
    let tmp = Scratch::new("whose_blind");
    let mut game = room(&tmp);
    let g = &mut game;
    run(g, r#"apply_condition("player", "blinded", 600)"#, 5);
    assert_eq!(field(g, "eyes"), "player:blind", "outside a fight he is the one walked");
    g.walk_alone("Seer").expect("Seer walks alone");
    frames(g, 5);
    assert_eq!(field(g, "eyes"), "Seer:darkvision", "a member walked alone sees");
    g.walk_alone("party").expect("the party walks");
    assert_eq!(g.turn_command("start"), "fight");
    turn_of(g, "Seer");
    let sees = light();
    assert_eq!(field(g, "eyes"), "Seer:darkvision");
    turn_of(g, "player");
    let blind = light();
    assert_eq!((field(g, "eyes").as_str(), field(g, "sight").as_str()), ("player:blind", "Foe:unseen:blind"));
    assert!(sees > blind * 3.0, "the picture on Seer's turn {sees}, on the blinded hero's {blind}");
    // On the foe's turn, not fast: the eyes of the one who acted last, without the dark.
    turn_of(g, "Plain");
    let mut eyes = Vec::new();
    for _ in 0..3 {
        let was = whose(g);
        g.turn_command("end");
        for _ in 0..400 {
            frames(g, 1);
            if whose(g) != was {
                eyes.push((whose(g), field(g, "eyes")));
            }
            if ["player", "Seer", "Plain"].contains(&whose(g).as_str()) && whose(g) != was {
                break;
            }
        }
    }
    let of_foe: Vec<&String> = eyes.iter().filter(|(w, _)| w == "Foe").map(|(_, e)| e).collect();
    assert!(!of_foe.is_empty(), "{eyes:?}");
    assert!(of_foe.iter().all(|e| !e.contains(":blind") && **e == *of_foe[0]), "{eyes:?}");
}

/// The blocks drawn low (`walls=DRAWN/LOW`).
fn low(g: &Game) -> i32 {
    field(g, "walls").split('/').nth(1).and_then(|c| c.parse().ok()).unwrap_or_else(|| panic!("walls={}", field(g, "walls")))
}

/// Inside a building the walls are cut away for the one whose eyes the screen shows: the hero in the north room, Seer with the foe in the
/// south one, an inner wall of twelve pieces between them. It is low on the hero's turn and whole on Seer's. (`RUSTPG_WALLS_SHOT=DIR` writes the two pictures.)
#[test]
fn the_walls_inside_are_cut_away_for_the_one_whose_turn_it_is() {
    if !crate::common::start("whose_eyes::the_walls_inside_are_cut_away_for_the_one_whose_turn_it_is", 960, 540, 1.0 / 20.0) {
        return;
    }
    see_every_frame();
    let tmp = Scratch::new("whose_walls");
    let mut game = open(
        &tmp,
        "eyerooms",
        14,
        (8, 3),
        |m| {
            m.lighting.mode = LightMode::Indoors;
            let floor = m.material_value("wood_floor").unwrap();
            m.ground.paint_rect((0.0, 0.0), (14.0 * 32.0, 12.0 * 32.0), floor);
            let mut wall = |prop: &str, x: i32, y: i32| {
                let def = m.decor_slot(prop);
                m.decor.push(Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            };
            for x in 1..=12 {
                for y in [64, 192, 320] {
                    wall("grey_stone_wall_thin", x * 32 + 16, y);
                }
            }
            for y in 2..=9 {
                wall("grey_stone_wall_thin_side", 36, (y + 1) * 32);
                wall("grey_stone_wall_thin_side", 412, (y + 1) * 32);
            }
            put(m, EntityKind::Character, SEER, "Seer", 5, 8);
            put(m, EntityKind::Character, FOE, "Foe", 9, 8);
        },
        |p| {
            let mut seer = p.db.character(FRIEND).unwrap().clone();
            seer.id = SEER.into();
            p.db.characters.push(seer);
            for (id, initiative) in [(SEER, 40), (FOE, -60)] {
                let c = p.db.characters.iter_mut().find(|c| c.id == id).unwrap();
                c.behavior = Behavior::Static;
                let s = c.stats.get_or_insert_with(StatBlock::default);
                s.initiative = Some(initiative);
                if id == FOE {
                    (s.speed_ft, s.attacks) = (1, Vec::new());
                }
            }
        },
    );
    let g = &mut game;
    let shot = |name: &str| {
        if let Ok(dir) = std::env::var("RUSTPG_WALLS_SHOT") {
            picture().export_png(&format!("{dir}/{name}.png"));
        }
    };
    hit_points(g, 5000, 5000);
    run(g, r#"join_party("Seer")"#, 10);
    let north = low(g);
    assert_eq!(field(g, "eyes"), "player");
    assert_eq!(g.turn_command("start"), "fight");
    turn_of(g, "Seer");
    let south = low(g);
    shot("walls-seer");
    assert_eq!((field(g, "eyes").as_str(), field(g, "tile").as_str()), ("Seer", "(8,3)"), "the hero is where they were");
    assert_eq!(north, south + 12, "the inner wall is low for the hero and whole for Seer");
    turn_of(g, "player");
    shot("walls-hero");
    assert_eq!(low(g), north, "on the hero's turn as before the fight");
    turn_of(g, "Seer");
    assert_eq!(low(g), south);
}
