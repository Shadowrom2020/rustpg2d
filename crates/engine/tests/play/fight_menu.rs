//! A fight played through its action bar and choice windows, as a player does it, by the pointer and by the keys
//! (`runtime/turns/ui.rs`, `menu.rs`): every entry of the bar chosen at least once, with the windows some open (Attack:
//! strike or throw; Magic, with a spell's modes after it; Class; Ready) and the targets the others ask for, and every way
//! out of them (Esc, the right button, a click beside the window, no one under the cursor), none of which costs the turn
//! anything. In a test room: the hero, a fighter 1 / wizard 5 with two handaxes, 1000 hit points; *Gob* beside
//! them at 4,6 and *Far* at 12,6, foes that any blow hits and that fail their saves.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::EquipSlot;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::{vec2, KeyCode, MouseButton};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::{LightMode, Map, MapLighting};
use rustpg_engine::runtime::input::inject_mouse;
use rustpg_engine::runtime::Game;
use rustpg_engine::skin::SkinColor;
use rustpg_engine::srd::{Abilities, Mode};

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, click, click_with, list, press, put, run, FOE};

/// The room with the fight begun and the hero's first turn come.
fn fight(tmp: &Scratch, map: impl FnOnce(&mut Map)) -> Game {
    let mut game = testroom::open(
        tmp,
        "menuroom",
        18,
        (3, 6),
        |m| {
            put(m, EntityKind::Character, FOE, "Gob", 4, 6);
            put(m, EntityKind::Character, FOE, "Far", 12, 6);
            // (Night there is black: the hour decides who sees whom.)
            m.lighting = MapLighting { mode: LightMode::Outdoor, darkness: 1.0, night_color: SkinColor([0, 0, 0, 255]), ..m.lighting };
            map(m);
        },
        |_| {},
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    g.world.hero.more_classes = vec![HeroClass { class: "wizard".into(), level: 5, ..Default::default() }];
    g.world.hero.level = 6;
    g.world.person.abilities = Abilities([20, 14, 30, 20, 10, 10]);
    g.world.hero.slots_spent = [0; 9];
    let spells = ["fire-bolt", "burning-hands", "chromatic-orb"];
    g.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    g.world.hero.prepared = g.world.hero.spells.iter().cloned().collect();
    testroom::hit_points(g, 1000, 1000);
    hands(g, Some("handaxe"), Some("handaxe"));
    // (A diamond worth 50 GP for the orb.)
    run(g, r#"give_item("component-pouch", 1)"#, 3);
    run(g, "set_hour(12.0)", 3);
    g.turn_command("start");
    assert!(until(g, 600, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    my_turn(g);
    game
}

fn hands(game: &mut Game, right: Option<&str>, left: Option<&str>) {
    *game.world.hero.equipment.slot_mut(EquipSlot::Weapon) = right.map(|i| ItemStack::new(i, 1));
    *game.world.hero.equipment.slot_mut(EquipSlot::Offhand) = left.map(|i| ItemStack::new(i, 1));
    frames(game, 2);
}

/// `combat=` before its list of fighters: `(whose, moved/speed, action and bonus left, what is aimed or chosen)`.
pub fn turn(game: &Game) -> (String, String, String, String) {
    let c = field(game, "combat");
    let head = c.split('@').next().unwrap_or_default().to_string();
    let v: Vec<&str> = head.split(':').collect();
    let at = |k: usize| v.get(k).copied().unwrap_or_default().to_string();
    (at(1), at(2), at(3), v.get(4..).unwrap_or_default().join(":"))
}

/// What the action and the bonus action have left (`AB`, `-B`…), and what is aimed or chosen now.
fn left(game: &Game) -> String {
    turn(game).2
}

fn aimed(game: &Game) -> String {
    turn(game).3
}

/// Until the hero can act (the foes' turns played by the AI, blows landed, walks over).
pub fn my_turn(game: &mut Game) {
    let come = until(game, 6000, |g| turn(g).0 == "player" && field(g, "react") == "-");
    assert!(come, "the hero's turn never came: {}", field(game, "combat"));
    frames(game, 40);
}

/// A click on the bar's button `id`.
pub fn button(game: &mut Game, id: &str) {
    let at = game.fight_button_pos(id).unwrap_or_else(|| panic!("no button {id}"));
    click(game, at);
}

/// A click on tile `x`, `y` of the map.
fn click_tile(game: &mut Game, x: i32, y: i32) {
    let at = game.tile_to_screen(x as f32, y as f32);
    click(game, at);
    frames(game, 40);
}

/// A click on the row of the open window that begins with `label`.
pub fn row(game: &mut Game, label: &str) {
    let k = row_at(game, label);
    let at = game.fight_menu_row_pos(k).unwrap_or_else(|| panic!("row {k} is not shown"));
    click(game, at);
}

fn row_at(game: &mut Game, label: &str) -> usize {
    let menu = game.turn_command("menu");
    let rows = menu.split_once('[').map_or("", |r| r.1).trim_end_matches(']');
    let found = rows.split(" | ").position(|r| r.trim_start_matches('>').split_once(':').is_some_and(|(_, l)| l.starts_with(label)));
    found.unwrap_or_else(|| panic!("no row {label}: {menu}"))
}

/// Ends the turn with its button; the next one of the hero's comes.
fn end_turn(game: &mut Game) {
    button(game, "end");
    assert_ne!(turn(game).0, "player", "the turn is over: {}", field(game, "combat"));
    my_turn(game);
    assert_eq!(left(game), "AB", "a new turn: {}", field(game, "combat"));
}

pub fn log(game: &mut Game) -> String {
    game.turn_command("log 400")
}

/// How much `hp` of the fighter `name` is gone since `before`.
fn hp(game: &Game, name: &str) -> i32 {
    let foes = list(game, "foes");
    let f = foes.iter().find_map(|f| f.split_once(':').filter(|(n, _)| *n == name)).unwrap_or_else(|| panic!("no {name} in {foes:?}"));
    f.1.split('/').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{foes:?}"))
}

fn toasts(game: &Game) -> String {
    list(game, "toasts").join(" / ")
}

/// The conditions of the character `name`.
fn effects(game: &Game, name: &str) -> String {
    list(game, "npc_effects").into_iter().find(|e| e.starts_with(&format!("{name}:"))).unwrap_or_default()
}

#[test]
fn attack_magic_and_class_are_chosen_with_the_pointer_and_called_off_for_nothing() {
    if !crate::common::start("fight_menu::attack_magic_and_class_are_chosen_with_the_pointer_and_called_off_for_nothing", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_menu_pointer");
    let mut game = fight(&tmp, |_| {});
    let g = &mut game;
    assert_eq!(left(g), "AB", "{}", field(g, "combat"));

    // Attack with a weapon that can be thrown: the window; Esc, the right button and a click beside it close it.
    for how in ["escape", "right button", "beside it"] {
        button(g, "attack");
        assert!(aimed(g).starts_with("menu=attack:0/2"), "strike or throw: {}", field(g, "combat"));
        match how {
            "escape" => press(g, KeyCode::Escape),
            "right button" => click_with(g, vec2(640.0, 250.0), MouseButton::Right),
            _ => click(g, vec2(640.0, 250.0)),
        }
        assert_eq!((aimed(g), left(g), turn(g).1), (String::new(), "AB".into(), "0/30".into()), "{how} closes the window, nothing spent or walked");
        assert_eq!(field(g, "menu"), "-", "{how}: no pause menu");
    }
    // Strike: aimed at a target; Esc and the right button call it off; no one under the cursor: said, nothing spent.
    for how in ["escape", "right button"] {
        button(g, "attack");
        row(g, "Strike");
        assert_eq!(aimed(g), "aim=attack", "{}", field(g, "combat"));
        match how {
            "escape" => press(g, KeyCode::Escape),
            _ => {
                let at = g.tile_to_screen(6.0, 8.0);
                click_with(g, at, MouseButton::Right);
            }
        }
        assert_eq!((aimed(g), left(g)), (String::new(), "AB".into()), "{how} calls it off");
        assert_eq!(field(g, "menu"), "-", "{how}: no pause menu");
    }
    button(g, "attack");
    row(g, "Strike");
    click_tile(g, 6, 8);
    assert!(toasts(g).contains("No one there"), "{}", toasts(g));
    assert_eq!((aimed(g).as_str(), left(g).as_str()), ("aim=attack", "AB"), "still aiming");
    let before = hp(g, "Gob");
    click_tile(g, 4, 6);
    assert_eq!((aimed(g).as_str(), left(g).as_str()), ("", "-B"), "the action: {}", field(g, "combat"));
    assert!(hp(g, "Gob") < before, "struck: {}", log(g));

    // Off-hand: the other light axe strikes as a bonus action.
    let before = hp(g, "Gob");
    button(g, "offhand");
    assert_eq!(aimed(g), "aim=offhand");
    click_tile(g, 4, 6);
    assert_eq!(left(g), "--", "the bonus action too: {}", field(g, "combat"));
    assert!(hp(g, "Gob") < before, "the off-hand's blow: {}", log(g));
    // Nothing is left: each says so and opens nothing.
    for (id, why) in [("attack", "Action used"), ("dash", "Action used"), ("offhand", "Bonus action used")] {
        button(g, id);
        assert!(toasts(g).contains(why), "{id}: {}", toasts(g));
        assert_eq!((aimed(g).as_str(), left(g).as_str()), ("", "--"));
    }
    end_turn(g);

    // Throw: the handaxe at the far foe, and it lies there.
    let before = hp(g, "Far");
    button(g, "attack");
    row(g, "Throw");
    let (x, y) = g.named_entity_tile("Far").expect("Far");
    click_tile(g, x as i32, y as i32);
    assert_eq!(left(g), "-B", "{} {}", field(g, "combat"), toasts(g));
    assert!(hp(g, "Far") < before, "thrown: {}", log(g));
    assert_eq!(g.world.hero.equipment.item(EquipSlot::Weapon), None, "the hand is empty");
    hands(g, Some("handaxe"), Some("handaxe"));
    end_turn(g);

    // Magic: a cantrip at a creature. Called off once from the window and once from the aim.
    button(g, "magic");
    assert!(aimed(g).starts_with("menu=cast:"), "{}", field(g, "combat"));
    press(g, KeyCode::Escape);
    button(g, "magic");
    row(g, "Fire Bolt");
    assert_eq!(aimed(g), "aim=cast:fire-bolt");
    press(g, KeyCode::Escape);
    assert_eq!((aimed(g).as_str(), left(g).as_str()), ("", "AB"));
    let before = hp(g, "Gob");
    button(g, "magic");
    row(g, "Fire Bolt");
    click_tile(g, 4, 6);
    assert_eq!(left(g), "-B", "{} {}", field(g, "combat"), toasts(g));
    assert!(hp(g, "Gob") < before && log(g).contains("Fire Bolt"), "{}", log(g));
    end_turn(g);
    // A spell with modes: which way first; a click beside that window casts nothing and spends no slot.
    button(g, "magic");
    row(g, "Chromatic Orb");
    assert!(aimed(g).starts_with("menu=mode:"), "which damage type: {}", field(g, "combat"));
    click(g, vec2(640.0, 100.0));
    assert_eq!((aimed(g).as_str(), left(g).as_str(), g.world.hero.slots_spent[0]), ("", "AB", 0));
    let before = hp(g, "Gob");
    button(g, "magic");
    row(g, "Chromatic Orb");
    row(g, "Thunder");
    assert!(field_whole(g).contains("aim=cast:chromatic-orb@1@"), "with a slot of level 1: {}", field_whole(g));
    click_tile(g, 4, 6);
    assert_eq!((left(g).as_str(), g.world.hero.slots_spent[0]), ("-B", 1), "{} {}", field(g, "combat"), toasts(g));
    assert!(hp(g, "Gob") < before && log(g).contains("Chromatic Orb [Thunder]"), "{}", log(g));
    end_turn(g);
    // An area: the cone of flames towards the tile clicked.
    let before = hp(g, "Gob");
    button(g, "magic");
    row(g, "Burning Hands");
    click_tile(g, 5, 6);
    assert_eq!((left(g).as_str(), g.world.hero.slots_spent[0]), ("-B", 2), "{} {}", field(g, "combat"), toasts(g));
    assert!(hp(g, "Gob") < before, "in the flames: {}", log(g));

    // Class: Second Wind, a bonus action, on the hero.
    g.world.hero.hp = Some(500);
    button(g, "class");
    assert!(aimed(g).starts_with("menu=class:"), "{}", field(g, "combat"));
    press(g, KeyCode::Escape);
    assert_eq!(left(g), "-B");
    button(g, "class");
    row(g, "Second Wind");
    assert_eq!(aimed(g), "aim=class:second-wind");
    press(g, KeyCode::Enter);
    frames(g, 20);
    assert_eq!(left(g), "--", "{} {}", field(g, "combat"), toasts(g));
    assert!(g.world.hero.hp.is_some_and(|h| (502..=511).contains(&h)), "1d10 + 1: {:?}", g.world.hero.hp);
    inject_mouse(None);
}

#[test]
fn dash_disengage_dodge_ready_and_search_are_chosen_with_the_keys() {
    if !crate::common::start("fight_menu::dash_disengage_dodge_ready_and_search_are_chosen_with_the_keys", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_menu_keys");
    let mut game = fight(&tmp, |_| {});
    let g = &mut game;

    // 4, Dash: the speed again.
    press(g, KeyCode::Key4);
    assert_eq!((turn(g).1.as_str(), left(g).as_str()), ("0/60", "-B"), "{}", field(g, "combat"));
    // Space ends the turn.
    press(g, KeyCode::Space);
    assert_ne!(turn(g).0, "player");
    my_turn(g);

    // 5, Disengage: walking away from the foe beside them lets it strike no opportunity attack.
    let (attacks, hits) = (g.world.dice.rolls.len(), g.world.hero.hp);
    press(g, KeyCode::Key5);
    assert_eq!(left(g), "-B");
    assert!(log(g).contains("disengages"), "{}", log(g));
    click_tile(g, 1, 10);
    assert!(until(g, 200, |g| field(g, "tile") == "(1,10)"), "walked: {}", field(g, "tile"));
    assert_eq!((g.world.dice.rolls.len(), g.world.hero.hp), (attacks, hits), "nobody struck: {}", log(g));
    press(g, KeyCode::Space);
    my_turn(g);

    // 6, Dodge: the foes' attacks until the next turn have Disadvantage.
    assert!(until(g, 10, |g| turn(g).0 == "player"));
    press(g, KeyCode::Key6);
    assert!(log(g).contains("dodges") && left(g) == "-B", "{}", log(g));
    g.world.dice.rolls.clear();
    press(g, KeyCode::Space);
    my_turn(g);
    let modes: Vec<Mode> = g.world.dice.rolls.iter().filter(|r| r.label.contains("attack")).map(|r| r.mode).collect();
    assert!(!modes.is_empty() && modes.iter().all(|m| *m == Mode::Disadvantage), "attacks on a dodging hero: {:?}", g.world.dice.rolls);

    // Tab goes along the bar, X chooses: from End turn (the last, chosen just now) round to Search, the tenth.
    for _ in 0..10 {
        press(g, KeyCode::Tab);
    }
    g.world.dice.rolls.clear();
    press(g, KeyCode::X);
    assert!(log(g).contains("searches") && left(g) == "-B", "{}", log(g));
    assert!(g.world.dice.rolls.iter().any(|r| r.id == "perception"), "a Perception check: {:?}", g.world.dice.rolls);
    press(g, KeyCode::Space);
    my_turn(g);

    // Ready (Tab back to it isn't bound: its button's key is none, nine is over the row): the attack, held for a foe
    // that comes within reach. The foes stand far off first.
    run(g, r#"place("Gob", 9, 3); place("Far", 14, 6); place("player", 3, 6)"#, 5);
    button(g, "ready");
    assert!(aimed(g).starts_with("menu=ready:0/"), "{}", field(g, "combat"));
    press(g, KeyCode::Escape);
    assert_eq!((aimed(g).as_str(), left(g).as_str()), ("", "AB"));
    button(g, "ready");
    // (Down and up move the row; X picks it as Enter does.)
    press(g, KeyCode::Down);
    assert!(aimed(g).starts_with("menu=ready:1/"), "{}", field(g, "combat"));
    press(g, KeyCode::Up);
    press(g, KeyCode::X);
    assert_eq!(left(g), "-B");
    assert!(field_whole(g).contains("player^attack"), "held: {}", field_whole(g));
    let sum = hp(g, "Gob") + hp(g, "Far");
    press(g, KeyCode::Space);
    my_turn(g);
    assert!(hp(g, "Gob") + hp(g, "Far") < sum, "the held attack struck who came: {}", log(g));
    assert!(!field_whole(g).contains("^attack"), "and is spent");

    // Ready a spell: its slot is spent now, and the first to come within its range takes it.
    run(g, r#"place("Gob", 9, 3); place("Far", 14, 6)"#, 5);
    button(g, "ready");
    row(g, "Chromatic Orb");
    // (Its kind of damage is chosen now, and kept until it goes off.)
    row(g, "Cold");
    assert_eq!((left(g).as_str(), g.world.hero.slots_spent[0]), ("-B", 1), "{}", field(g, "combat"));
    assert!(field_whole(g).contains("player^chromatic-orb"), "held: {}", field_whole(g));
    let sum = hp(g, "Gob") + hp(g, "Far");
    press(g, KeyCode::Space);
    my_turn(g);
    assert!(hp(g, "Gob") + hp(g, "Far") < sum, "the held spell struck who came: {}", log(g));
    inject_mouse(None);
}

/// `combat=` whole, its fighters too.
fn field_whole(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" combat=").expect("combat=") + 8;
    status[at..].split(" death_saves=").next().unwrap_or_default().to_string()
}

#[test]
fn help_hide_grapple_shove_and_a_walk_up_to_a_foe_are_chosen_with_the_pointer() {
    if !crate::common::start("fight_menu::help_hide_grapple_shove_and_a_walk_up_to_a_foe_are_chosen_with_the_pointer", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_menu_hands");
    let mut game = fight(&tmp, |_| {});
    let g = &mut game;

    // Help: only against a foe beside them.
    button(g, "help");
    assert_eq!(aimed(g), "aim=help");
    let (x, y) = g.named_entity_tile("Far").expect("Far");
    if !toasts(g).is_empty() {
        frames(g, 100);
    }
    let near = (x as i32 - 3).abs().max((y as i32 - 6).abs()) <= 1;
    if !near {
        click_tile(g, x as i32, y as i32);
        assert!(toasts(g).contains("Help against a foe next to you"), "{}", toasts(g));
        assert_eq!((aimed(g).as_str(), left(g).as_str()), ("aim=help", "AB"));
    }
    click_tile(g, 4, 6);
    assert_eq!(left(g), "-B", "{}", field(g, "combat"));
    assert!(log(g).contains(": helps"), "{}", log(g));
    end_turn(g);

    // Hide in the open by day: nowhere to, and nothing spent. In the dark (the foes have no darkvision): hidden once
    // the check meets 15.
    button(g, "hide");
    assert!(toasts(g).contains("Nowhere to hide here"), "{}", toasts(g));
    assert_eq!(left(g), "AB");

    // Grapple with both hands full: refused. With one free: held, and it can't leave; again on it: let go.
    button(g, "grapple");
    click_tile(g, 4, 6);
    assert!(toasts(g).contains("No free hand"), "{}", toasts(g));
    assert_eq!(left(g), "AB");
    press(g, KeyCode::Escape);
    hands(g, Some("handaxe"), None);
    for _ in 0..4 {
        button(g, "grapple");
        assert_eq!(aimed(g), "aim=grapple");
        click_tile(g, 4, 6);
        assert_eq!(left(g), "-B", "{}", field(g, "combat"));
        if effects(g, "Gob").contains("grappled") {
            break;
        }
        end_turn(g);
    }
    assert!(effects(g, "Gob").contains("grappled"), "held: {} {}", effects(g, "Gob"), log(g));
    assert!(field_whole(g).contains("player>Gob"), "{}", field_whole(g));
    end_turn(g);
    assert_eq!(g.named_entity_tile("Gob").map(|t| (t.0 as i32, t.1 as i32)), Some((4, 6)), "it went nowhere");

    // Shove: knocked prone.
    for _ in 0..4 {
        button(g, "shove");
        assert_eq!(aimed(g), "aim=shove");
        click_tile(g, 4, 6);
        assert_eq!(left(g), "-B", "{}", field(g, "combat"));
        if effects(g, "Gob").contains("prone") {
            break;
        }
        end_turn(g);
    }
    assert!(effects(g, "Gob").contains("prone"), "{} {}", effects(g, "Gob"), log(g));
    end_turn(g);

    // The dark: hidden (`sneak=`…): the foes' next attacks find no one they see.
    run(g, "set_hour(0.0)", 5);
    let mut hid = false;
    for _ in 0..8 {
        button(g, "hide");
        assert_eq!(left(g), "-B", "in the dark: {} {}", toasts(g), field(g, "sight"));
        frames(g, 10);
        hid = log(g).rsplit(" | ").find(|l| l.contains("hide")).is_some_and(|l| l.ends_with(": hides"));
        if hid {
            break;
        }
        end_turn(g);
    }
    assert!(hid, "hidden: {}", log(g));
    end_turn(g);
    run(g, "set_hour(12.0)", 5);

    // Grapple again on the one held: let go, for nothing.
    if field_whole(g).contains("player>Gob") {
        button(g, "grapple");
        click_tile(g, 4, 6);
    }
    assert!(!field_whole(g).contains("player>Gob") && left(g) == "AB", "{}", field_whole(g));
    // A click on a foe out of reach: walks up and strikes, in one.
    run(g, r#"place("Gob", 16, 2); place("Far", 8, 6); place("player", 3, 6)"#, 5);
    let before = hp(g, "Far");
    click_tile(g, 8, 6);
    assert!(until(g, 200, |g| left(g) == "-B"), "walked up and struck: {} {}", field(g, "combat"), toasts(g));
    frames(g, 40);
    assert!(hp(g, "Far") < before && turn(g).1 != "0/30", "{} {}", log(g), field(g, "combat"));
    // A click on open ground walks there with what is left; too far is said.
    let here = field(g, "tile");
    click_tile(g, 1, 1);
    assert!(toasts(g).contains("Too far"), "{}", toasts(g));
    assert_eq!(field(g, "tile"), here);
    inject_mouse(None);
}
