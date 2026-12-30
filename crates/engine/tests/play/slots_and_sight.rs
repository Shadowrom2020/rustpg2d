//! What a spell or an action asks and does by the last word of its text (SRD 5.2.1; the blocks and the spells are the starter
//! library's own): "a creature you can see", "enters the area" for one who is pushed into it, a duration and a bonus that grow with
//! the slot, Aid for those who lack it, a pull up to a size, a push on a successful save, "100 Hit Points or fewer"; and the
//! computer's healer who walks to an ally that is down.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::SpellPart;
use rustpg_engine::srd::conditions::Buff;
use rustpg_engine::srd::statblock::Size;
use rustpg_engine::srd::{Ability, StatBlock, StatSpell, StatSpellcasting};

use crate::areas_and_counts::{companion_hp, meadow, meadow_with, saves};
use crate::common::{field, frames, until, Scratch};
use crate::enemies_and_slots::{acts_like, cast, casting};
use crate::failed_saves::log;
use crate::spell_pieces::{my_turn, next_turn};

fn start(name: &str) -> bool {
    crate::common::start(&format!("slots_and_sight::{name}"), 640, 360, 1.0 / 20.0)
}

/// The tile a companion stands on (`kit:12/100…@12,6`).
pub(crate) fn tile_of(g: &Game, who: &str) -> (i32, i32) {
    let s = g.status();
    let c = s.split("companions=[").nth(1).and_then(|c| c.split(']').next()).unwrap_or_default().to_string();
    let at = c.split(&format!("{who}:")).nth(1).and_then(|x| x.split('@').nth(1)).unwrap_or_else(|| panic!("{who}: {c}"));
    let mut n = at.split(|x: char| !x.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse().unwrap());
    (n.next().unwrap(), n.next().unwrap())
}

/// The lines of the log that begin with `who` and hold `what`.
fn said(g: &mut Game, who: &str, what: &str) -> usize {
    log(g).split(" | ").filter(|l| l.starts_with(who) && l.contains(what)).count()
}

#[test]
fn nobody_is_taken_whom_the_caster_cannot_see() {
    if !start("nobody_is_taken_whom_the_caster_cannot_see") {
        return;
    }
    let tmp = Scratch::new("unseen");
    let mut game = casting(&tmp, &["hold-monster", "command", "fireball", "healing-word"], 1, "humanoid");
    let g = &mut game;
    // "Choose a creature that you can see within range."
    g.console_command(r#"apply_condition("Gob", "invisible", 600)"#);
    frames(g, 2);
    let slots = g.world.hero.slots_spent;
    assert_eq!(g.turn_command("cast hold-monster Gob"), "You can't see them", "{}", log(g));
    assert_eq!((g.world.hero.slots_spent, g.world.hero.concentration.is_none()), (slots, true), "nothing is paid");
    // One who can be seen first: the unseen one isn't among the others it takes ("one additional creature").
    cast(g, "command RatA slot 3");
    assert_eq!((saves(g, "WIS"), said(g, "Goblin", "WIS")), (2, 0), "the two rats: {}", log(g));
    // An area takes whoever stands in it, seen or not.
    next_turn(g);
    cast(g, "fireball 6 6 slot 3");
    assert!(said(g, "Goblin", "DEX") == 1, "{}", log(g));
    // A blinded caster sees nobody, and finds itself.
    next_turn(g);
    g.console_command(r#"apply_condition("player", "blinded", 600)"#);
    frames(g, 2);
    assert_eq!(g.turn_command("cast hold-monster RatA"), "You can't see them");
    g.world.hero.hp = Some(100);
    cast(g, "healing-word player slot 1");
    assert!(g.world.hero.hp > Some(100), "{}", log(g));
}

#[test]
fn misty_step_goes_only_where_the_caster_sees() {
    if !start("misty_step_goes_only_where_the_caster_sees") {
        return;
    }
    let tmp = Scratch::new("misty_blind");
    let mut game = casting(&tmp, &["misty-step", "dimension-door"], 1, "humanoid");
    let g = &mut game;
    let tile = |g: &Game| field(g, "tile");
    // "To an unoccupied space you can see": a blinded caster sees none, and pays nothing.
    g.console_command(r#"apply_condition("player", "blinded", 600)"#);
    frames(g, 2);
    let (slots, was) = (g.world.hero.slots_spent, tile(g));
    assert_eq!(g.turn_command("cast misty-step 3 9"), "You can't see them", "{}", log(g));
    assert_eq!((g.world.hero.slots_spent, tile(g)), (slots, was), "{}", log(g));
    // Dimension Door asks for no sight.
    cast(g, "dimension-door 3 9");
    assert_eq!(tile(g), "(3,9)", "{}", log(g));
    // Seeing again.
    next_turn(g);
    g.console_command(r#"remove_condition("player", "blinded")"#);
    frames(g, 2);
    cast(g, "misty-step 3 6");
    assert_eq!(tile(g), "(3,6)", "{}", log(g));
}

#[test]
fn a_point_that_must_be_seen_is_refused_to_the_blinded() {
    if !start("a_point_that_must_be_seen_is_refused_to_the_blinded") {
        return;
    }
    let tmp = Scratch::new("point_blind");
    let mut game = casting(&tmp, &["black-tentacles", "call-lightning", "arcane-hand", "mass-cure-wounds", "giant-insect", "fireball", "fog-cloud"], 1, "humanoid");
    let g = &mut game;
    let blinded = |g: &mut Game, on: bool| {
        g.console_command(if on { r#"apply_condition("player", "blinded", 600)"# } else { r#"remove_condition("player", "blinded")"# });
        frames(g, 2);
    };
    // "On ground that you can see", "a point you can see", "an unoccupied space that you can see": refused, and nothing is paid.
    blinded(g, true);
    let paid = |g: &Game| (g.world.hero.slots_spent, g.world.hero.concentration.is_none(), field(g, "areas"));
    let was = paid(g);
    for line in ["black-tentacles 10 6 slot 4", "call-lightning 10 6 slot 3", "arcane-hand RatA slot 5", "mass-cure-wounds 3 6 slot 5", "giant-insect 6 4 slot 4"] {
        assert_eq!(g.turn_command(&format!("cast {line}")), "You can't see them", "{line}: {}", log(g));
        assert_eq!(paid(g), was, "{line}: nothing is paid");
    }
    // "A point you choose within range": Fireball asks for no sight.
    cast(g, "fireball 10 6 slot 3");
    assert!(said(g, "Giant Rat", "DEX") >= 1, "{}", log(g));
    // Seeing again: they work, and the tentacles take one the caster can't see too ("each creature in that area").
    next_turn(g);
    blinded(g, false);
    g.console_command(r#"apply_condition("Gob", "invisible", 600)"#);
    frames(g, 2);
    cast(g, "black-tentacles 5 6 slot 4");
    assert_eq!(said(g, "Goblin", "STR"), 1, "unseen, but on ground that is seen: {}", log(g));
    next_turn(g);
    cast(g, "call-lightning 10 6 slot 3");
    let bolts = said(g, "Giant Rat", "DEX");
    // Called down again "in that way": the point is seen then too.
    next_turn(g);
    blinded(g, true);
    assert_eq!(g.turn_command("cast call-lightning 10 6 slot 0"), "You can't see them", "{}", log(g));
    blinded(g, false);
    cast(g, "call-lightning 10 6 slot 0");
    assert!(said(g, "Giant Rat", "DEX") > bolts, "{}", log(g));
    // The hand is moved without looking, but appears only where its caster sees.
    next_turn(g);
    cast(g, "arcane-hand RatA slot 5");
    next_turn(g);
    blinded(g, true);
    cast(g, "arcane-hand RatA slot 0");
    blinded(g, false);
    // Into a fog nobody sees, wherever its caster stands.
    next_turn(g);
    cast(g, "fog-cloud 12 1 slot 1");
    next_turn(g);
    assert_eq!(g.turn_command("cast mass-cure-wounds 12 1 slot 5"), "You can't see them", "{}", log(g));
    cast(g, "mass-cure-wounds 3 6 slot 5");
}

#[test]
fn outside_a_fight_the_blinded_find_no_place_for_a_spell_that_asks_for_one() {
    if !start("outside_a_fight_the_blinded_find_no_place_for_a_spell_that_asks_for_one") {
        return;
    }
    let tmp = Scratch::new("point_outside");
    let mut game = casting(&tmp, &["mass-cure-wounds", "cure-wounds"], 1, "humanoid");
    let g = &mut game;
    g.console_command("defeat_enemies()");
    assert!(until(g, 600, |g| field(g, "combat") == "off"), "{}", g.status());
    g.world.hero.slots_spent = [0; 9];
    g.world.hero.hp = Some(100);
    g.console_command(r#"apply_condition("player", "blinded", 600)"#);
    frames(g, 2);
    assert!(!g.cast_spell("mass-cure-wounds"));
    assert_eq!((g.world.hero.slots_spent, g.world.hero.hp), ([0; 9], Some(100)), "nothing is paid");
    assert!(g.status().contains("You can't see them"), "{}", g.status());
    assert!(g.cast_spell("cure-wounds"), "a touch asks for no sight: {}", g.status());
    g.console_command(r#"remove_condition("player", "blinded")"#);
    frames(g, 2);
    let hp = g.world.hero.hp;
    assert!(g.cast_spell("mass-cure-wounds"), "{}", g.status());
    assert!(g.world.hero.hp > hp, "{}", g.status());
}

#[test]
fn a_blinded_monster_picks_no_spell_whose_place_it_must_see() {
    if !start("a_blinded_monster_picks_no_spell_whose_place_it_must_see") {
        return;
    }
    // (Tremorsense finds the hero, but sees no point: without a place to aim at it does something else with its action.)
    for (blind, spell) in [(true, "arcane-hand"), (false, "arcane-hand"), (true, "conjure-fey"), (false, "conjure-fey")] {
        let tmp = Scratch::new("blind_caster");
        let magic = StatSpellcasting { level: 11, ability: Ability::Int, dc: 15, attack: 60, slots: vec![4, 3, 3, 3, 2, 1], spells: vec![StatSpell { spell: spell.into(), level: if spell == "arcane-hand" { 5 } else { 6 }, ..Default::default() }] };
        let mut game = crate::spell_pieces::room_with(&tmp, "fighter", 5, &[], 300, |p| {
            crate::failed_saves::stats(p, "goblin", |s| {
                (s.spellcasting, s.initiative, s.hp) = (Some(magic.clone()), Some(-90), 900);
                s.senses = "Tremorsense 60 ft.".into();
            });
        });
        let g = &mut game;
        my_turn(g);
        if blind {
            g.console_command(r#"apply_condition("Gob", "blinded", 600)"#);
            frames(g, 2);
        }
        next_turn(g);
        let l = log(g);
        let name = if spell == "arcane-hand" { "Goblin Archer: Arcane Hand" } else { "Goblin Archer: Conjure Fey" };
        assert_eq!(l.contains(name), !blind, "{spell}, blind {blind}: {l}");
        assert!(!blind || l.contains("Goblin Archer > "), "it attacks instead: {l}");
    }
}

/// [`room_with`]'s map with `add` done to it, from its `tweak`.
fn on_map(p: &rustpg_engine::project::Project, add: impl FnOnce(&mut Map)) {
    let mut m = p.load_map("spellroom").unwrap();
    add(&mut m);
    rustpg_engine::map::io::save(&m, &p.root.join("maps/spellroom.map")).unwrap();
}

/// A piece of scenery `def` with its feet at the foot of tile `x`, `y`.
fn piece(m: &mut Map, def: &str, (x, y): (i32, i32)) {
    let def = m.decor_slot(def);
    m.decor.push(Decor { def, x: x * 32 + 16, y: (y + 1) * 32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
}

/// [`casting`] with a thin wall along the foot of row 3, three tiles before the hero, a shut door in it at 4,3 and a counter at 2,5.
fn behind_a_wall(tmp: &Scratch, spells: &[&str]) -> Game {
    let mut game = crate::spell_pieces::room_with(tmp, "wizard", 20, spells, 900, |p| {
        crate::monster_tricks::held(p);
        on_map(p, |m| {
            for x in (0..16).filter(|x| *x != 4) {
                piece(m, "grey_stone_wall_thin", (x, 3));
            }
            piece(m, "counter", (2, 5));
            let uid = m.alloc_uid();
            let mut e = EntityInstance::new(uid, EntityKind::Prop, "room_door", 4.0 * 32.0 + 16.0, 4.0 * 32.0);
            e.name = "Way".into();
            m.entities.push(e);
        });
    });
    my_turn(&mut game);
    game
}

/// The picture of the screen into `RUSTPG_SEEN_PLACES_SHOT`, when it is set.
fn keep(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_SEEN_PLACES_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        crate::common::picture().export_png(&std::path::Path::new(&dir).join(name).to_string_lossy());
    }
}

#[test]
fn a_wall_hides_the_place_misty_step_goes_to() {
    if !crate::common::start("slots_and_sight::a_wall_hides_the_place_misty_step_goes_to", 1280, 720, 1.0 / 20.0) {
        return;
    }
    crate::common::see_every_frame();
    let tmp = Scratch::new("misty_wall");
    let mut game = behind_a_wall(&tmp, &["misty-step", "dimension-door"]);
    let g = &mut game;
    let tile = |g: &Game| field(g, "tile");
    assert_eq!(g.turn_command("aim misty-step 6 4"), "ok");
    frames(g, 20);
    keep("misty-step-shut-door.png");
    g.turn_command("cancel");
    // Behind the wall, on the floor of the wall's own tile across it, and behind the shut door: nothing is paid.
    let (slots, was) = (g.world.hero.slots_spent, tile(g));
    for to in ["3 1", "0 2", "3 3", "5 1", "5 2"] {
        assert_eq!(g.turn_command(&format!("cast misty-step {to}")), "You can't see them", "{to}: {}", log(g));
        assert_eq!((g.world.hero.slots_spent, tile(g)), (slots, was.clone()), "{to}: {}", log(g));
    }
    // Beside the wall.
    cast(g, "misty-step 3 4");
    assert_eq!(tile(g), "(3,4)", "{}", log(g));
    next_turn(g);
    // (Right before it the wall hides the tile beside too.)
    assert_eq!(g.turn_command("cast misty-step 3 3"), "You can't see them", "{}", log(g));
    // Over the counter, which is low.
    cast(g, "misty-step 0 4");
    next_turn(g);
    cast(g, "misty-step 3 6");
    assert_eq!(tile(g), "(3,6)", "{}", log(g));
    next_turn(g);
    // The door open: through it, not beside it.
    g.console_command(r#"set_state("Way", "open")"#);
    frames(g, 4);
    assert_eq!(g.turn_command("aim misty-step 6 4"), "ok");
    frames(g, 20);
    keep("misty-step-open-door.png");
    g.turn_command("cancel");
    assert_eq!(g.turn_command("cast misty-step 0 2"), "You can't see them", "{}", log(g));
    cast(g, "misty-step 5 1");
    assert_eq!(tile(g), "(5,1)", "{}", log(g));
    // Dimension Door asks for no sight.
    next_turn(g);
    cast(g, "dimension-door 0 9");
    assert_eq!(tile(g), "(0,9)", "{}", log(g));
}

#[test]
fn a_wall_hides_a_point_that_must_be_seen() {
    if !start("a_wall_hides_a_point_that_must_be_seen") {
        return;
    }
    let tmp = Scratch::new("point_wall");
    let mut game = behind_a_wall(&tmp, &["call-lightning", "fireball"]);
    let g = &mut game;
    let paid = |g: &Game| (g.world.hero.slots_spent, g.world.hero.concentration.is_none(), field(g, "areas"));
    let was = paid(g);
    for to in ["5 1", "10 2"] {
        assert_eq!(g.turn_command(&format!("cast call-lightning {to} slot 3")), "You can't see them", "{to}: {}", log(g));
        assert_eq!(paid(g), was, "{to}: nothing is paid");
    }
    // "A point you choose" asks for no sight.
    cast(g, "fireball 10 6 slot 3");
    next_turn(g);
    // Beside the wall, then through the open door.
    cast(g, "call-lightning 10 6 slot 3");
    assert!(g.world.hero.concentration.is_some(), "{}", log(g));
    next_turn(g);
    g.console_command(r#"set_state("Way", "open")"#);
    frames(g, 4);
    assert_eq!(g.turn_command("cast call-lightning 10 2 slot 0"), "You can't see them", "{}", log(g));
    cast(g, "call-lightning 5 1 slot 0");
}

#[test]
fn outside_a_fight_misty_step_stops_at_a_wall() {
    if !start("outside_a_fight_misty_step_stops_at_a_wall") {
        return;
    }
    // Straight ahead (east), six tiles: with a wall across at column 6 up to it, with one right before the hero nowhere.
    for (wall, to) in [(None, Some("(9,6)")), (Some(6), Some("(5,6)")), (Some(4), None)] {
        let tmp = Scratch::new("misty_outside");
        let mut game = crate::spell_pieces::room_with(&tmp, "wizard", 20, &["misty-step"], 1, |p| {
            crate::monster_tricks::held(p);
            on_map(p, |m| {
                m.entities.iter_mut().filter(|e| e.name == "Gob").for_each(|e| (e.x, e.y) = (32.0 * 14.0 + 16.0, 31.0));
                for y in 0..12 {
                    if let Some(x) = wall {
                        piece(m, "grey_stone_wall", (x, y));
                    }
                }
            });
        });
        let g = &mut game;
        g.console_command("defeat_enemies()");
        assert!(until(g, 600, |g| field(g, "combat") == "off"), "{}", g.status());
        g.world.hero.slots_spent = [0; 9];
        let was = field(g, "tile");
        frames(g, 60);
        assert_eq!(g.cast_spell("misty-step"), to.is_some(), "{wall:?}: {}", g.status().split(" toast").nth(1).unwrap_or_default());
        frames(g, 10);
        assert_eq!(field(g, "tile"), to.map_or(was, String::from), "{wall:?}");
        assert_eq!(g.world.hero.slots_spent != [0; 9], to.is_some(), "{wall:?}: nothing is paid when it is refused");
        assert!(to.is_some() || g.status().contains("You can't see them"), "{}", g.status());
    }
}

#[test]
fn a_monster_picks_no_place_behind_a_wall() {
    if !start("a_monster_picks_no_place_behind_a_wall") {
        return;
    }
    // Badly hurt, the hero beside it: as far off as Misty Step goes, which is east unless a wall stands there (at column 6).
    let magic = |spell: &str, level: u32| StatSpellcasting { level: 11, ability: Ability::Int, dc: 15, attack: 60, slots: vec![4, 3, 3, 3, 2, 1], spells: vec![StatSpell { spell: spell.into(), level, ..Default::default() }] };
    let wall = |p: &rustpg_engine::project::Project, gob: i32| {
        on_map(p, |m| {
            (0..12).for_each(|y| piece(m, "grey_stone_wall", (6, y)));
            m.entities.iter_mut().filter(|e| e.name == "Gob").for_each(|e| e.x = gob as f32 * 32.0 + 16.0);
        });
    };
    for walled in [false, true] {
        let tmp = Scratch::new("misty_monster");
        let mut game = crate::spell_pieces::room_with(&tmp, "fighter", 5, &[], 300, |p| {
            crate::multiattack::library_spells(p);
            // (It doesn't run.)
            p.db.characters.iter_mut().filter(|c| c.id == "goblin").for_each(|c| c.behavior = rustpg_engine::defs::Behavior::Static);
            crate::failed_saves::stats(p, "goblin", |s| (s.spellcasting, s.initiative, s.hp) = (Some(magic("misty-step", 2)), Some(-90), 900));
            if walled {
                wall(p, 4);
            }
        });
        let g = &mut game;
        my_turn(g);
        g.console_command(r#"heal_character("Gob", -500)"#);
        frames(g, 2);
        assert_eq!(g.turn_command("end"), "ok");
        assert!(until(g, 4000, |g| crate::spell_pieces::foe_tile(g, "Gob") != (4, 6)), "it stays: {}", log(g));
        let x = crate::spell_pieces::foe_tile(g, "Gob").0;
        assert!(log(g).contains("Misty Step"), "{}", log(g));
        assert_eq!(x > 6, !walled, "walled {walled}: at column {x}: {}", log(g));
    }
    // A spell for a place it must see, the hero on the other side of the wall (it feels them there, and walks nowhere).
    for walled in [false, true] {
        let tmp = Scratch::new("hand_monster");
        let mut game = crate::spell_pieces::room_with(&tmp, "fighter", 5, &[], 300, |p| {
            crate::failed_saves::stats(p, "goblin", |s| {
                (s.spellcasting, s.initiative, s.hp, s.speed_ft) = (Some(magic("arcane-hand", 5)), Some(-90), 900, 1);
                s.senses = "Tremorsense 60 ft.".into();
            });
            if walled {
                wall(p, 8);
            }
        });
        let g = &mut game;
        my_turn(g);
        if field(g, "combat") != "off" {
            g.turn_command("end");
            until(g, 4000, |g| field(g, "combat") == "off" || field(g, "combat").starts_with("2:player"));
        }
        assert_eq!(field(g, "areas").contains("arcane-hand") || log(g).contains("Goblin Archer: Arcane Hand"), !walled, "walled {walled}: {} {}", field(g, "combat"), log(g));
    }
}

#[test]
fn whoever_is_pushed_into_an_area_enters_it() {
    if !start("whoever_is_pushed_into_an_area_enters_it") {
        return;
    }
    // Moonbeam: "when it enters the spell's area or ends its turn there": pushed in it saves, once a turn.
    let tmp = Scratch::new("pushed_in");
    let mut game = casting(&tmp, &["moonbeam", "thunderwave", "spike-growth", "stinking-cloud"], 1, "humanoid");
    let g = &mut game;
    cast(g, "moonbeam 7 6 slot 2");
    assert_eq!(saves(g, "CON"), 0, "nobody is in it: {}", log(g));
    assert!(g.chasm_command("push Gob 1 0 3").starts_with("moved 3 "));
    assert_eq!((saves(g, "CON"), said(g, "Goblin", "CON")), (1, 1), "{}", log(g));
    g.chasm_command("push Gob -1 0 3");
    g.chasm_command("push Gob 1 0 3");
    assert_eq!(saves(g, "CON"), 1, "once a turn: {}", log(g));
    g.chasm_command("push Gob -1 0 3");

    // By a spell: Thunderwave's own save, then the beam's, and the rest of the wave is as ever.
    next_turn(g);
    let before = saves(g, "CON");
    cast(g, "thunderwave 4 6 slot 1");
    assert_eq!(saves(g, "CON"), before + 2, "the wave's and the beam's: {}", log(g));
    assert!(said(g, "Goblin", "pushed") == 1, "{}", log(g));

    // Spike Growth: "When a creature moves into or within the area": not one that is pushed.
    let tmp = Scratch::new("moves_into");
    let mut game = casting(&tmp, &["spike-growth", "stinking-cloud"], 1, "humanoid");
    let g = &mut game;
    cast(g, "spike-growth 11 6 slot 2");
    let before = log(g);
    assert!(g.chasm_command("push Gob 1 0 4").starts_with("moved 4 "));
    assert_eq!(log(g), before, "no thorn hurts it");
    // Stinking Cloud: "Each creature that starts its turn in the Sphere".
    let tmp = Scratch::new("starts_there");
    let mut game = casting(&tmp, &["stinking-cloud"], 1, "humanoid");
    let g = &mut game;
    cast(g, "stinking-cloud 11 6 slot 3");
    let there = saves(g, "CON");
    assert!(g.chasm_command("push Gob 1 0 5").starts_with("moved 5 "));
    assert_eq!(said(g, "Goblin", "CON"), 0, "{there} {}", log(g));
    next_turn(g);
    assert_eq!(said(g, "Goblin", "CON"), 1, "{}", log(g));
}

#[test]
fn a_higher_slot_lasts_longer_and_gives_more() {
    if !start("a_higher_slot_lasts_longer_and_gives_more") {
        return;
    }
    let tmp = Scratch::new("longer");
    let mut game = casting(&tmp, &["dominate-person", "hex", "bestow-curse", "conjure-minor-elementals", "magic-weapon"], 1, "humanoid");
    let g = &mut game;
    let hours = |g: &Game| g.world.hero.concentration.as_ref().map(|c| (c.0.split('@').next().unwrap().to_string(), (c.1 / 60.0).round() as i32));
    // "Your Concentration can last longer with a spell slot of level 6 (up to 10 minutes), 7 (up to 1 hour), or 8+ (up to 8 hours)."
    for (line, id, minutes) in [("dominate-person Gob slot 5", "dominate-person", 1), ("dominate-person Gob slot 7", "dominate-person", 60), ("hex Gob slot 1", "hex", 60), ("hex Gob slot 3", "hex", 480)] {
        g.world.hero.slots_spent = [0; 9];
        cast(g, line);
        assert_eq!(hours(g), Some((id.to_string(), minutes)), "{line}: {}", log(g));
        next_turn(g);
    }
    // "If you use a level 5+ spell slot, the spell doesn't require Concentration, and the duration becomes 8 hours": Hex goes on.
    cast(g, "bestow-curse Gob slot 5");
    assert_eq!(hours(g).map(|h| h.0), Some("hex".into()), "{}", log(g));
    // (Its first effect, the extra damage, is a mark the caster holds.)
    let cursed = g.world.hero.effects.iter().find(|a| a.source.starts_with("bestow-curse")).and_then(|a| a.remaining);
    assert_eq!(cursed.map(|r| (r / 3600.0).round() as i32), Some(8), "{cursed:?} {}", log(g));
    next_turn(g);
    // "The damage increases by 1d8 for each spell slot level above 4"; "The bonus increases to +2 with a level 3-5 spell slot".
    let dice = |g: &Game, id: &str| -> Vec<String> {
        g.world.hero.effects.iter().filter(|a| a.source.starts_with(id)).filter_map(|a| if let Some(Buff::HitDamage { dice, .. } | Buff::AttackDie { dice, .. }) = &a.buff { Some(dice.clone()) } else { None }).collect()
    };
    g.world.hero.slots_spent = [0; 9];
    cast(g, "conjure-minor-elementals 3 6 slot 6");
    assert_eq!(dice(g, "conjure-minor-elementals"), ["4d8"], "{}", log(g));
    next_turn(g);
    cast(g, "magic-weapon player slot 3");
    assert_eq!(dice(g, "magic-weapon"), ["2", "2"], "{}", log(g));
}

#[test]
fn aid_goes_to_those_who_lack_it() {
    if !start("aid_goes_to_those_who_lack_it") {
        return;
    }
    // The hero and Kit have it; cast for Fen, "up to three creatures" are those who lack it: Fen alone. From a higher slot all three.
    for (slot, kit, fen, lines) in [(2, 105, 105, 1), (3, 110, 110, 3)] {
        let tmp = Scratch::new("aid");
        let mut game = meadow(&tmp, (6, 6), [(7, 6), (8, 6)], &acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0));
        let g = &mut game;
        g.world.hero.spells.insert("aid".into());
        g.world.hero.prepared.push("aid".into());
        my_turn(g);
        g.console_command(r#"cast_spell("aid", "kit", true)"#);
        g.console_command(r#"cast_spell("aid", "player", true)"#);
        frames(g, 6);
        let said = |g: &mut Game| log(g).matches("hit point maximum").count();
        assert_eq!((said(g), companion_hp(g, "kit"), companion_hp(g, "fen")), (2, 105, 100), "{}", log(g));
        cast(g, &format!("aid fen slot {slot}"));
        assert_eq!((companion_hp(g, "kit"), companion_hp(g, "fen"), said(g)), (kit, fen, 2 + lines), "{}", log(g));
        // Once more on one who has it: nothing is gained, nothing is said.
        g.console_command(r#"cast_spell("aid", "fen", true)"#);
        frames(g, 6);
        assert_eq!((companion_hp(g, "fen"), said(g)), (fen, 2 + lines), "{}", log(g));
        assert!(!log(g).contains("+0 "), "{}", log(g));
    }
}

/// Kit, played by the computer, knows `spells` (their levels) and stands ten tiles from Fen, who goes down; until Kit's turn is over.
fn kit_and_fen(tmp: &Scratch, spells: &[(&str, u32)], gap: i32) -> Game {
    let magic = StatSpellcasting { level: 3, ability: Ability::Wis, dc: 12, attack: 4, slots: vec![4], spells: spells.iter().map(|(s, l)| StatSpell { spell: (*s).into(), level: *l, ..Default::default() }).collect() };
    let mut game = meadow_with(tmp, (6, 9), [(4, 2), (4 + gap, 2)], &acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0), |s| (s.spellcasting, s.speed_ft) = (Some(magic.clone()), 30));
    let g = &mut game;
    g.turn_command("ai kit on");
    my_turn(g);
    g.console_command(r#"heal_character("fen", -100)"#);
    frames(g, 4);
    assert!(g.status().contains("+fen!") && companion_hp(g, "fen") == 0, "fen is down: {} {}", log(g), g.status().split(" combat=").nth(1).unwrap().split(" bodies").next().unwrap());
    g.turn_command("end");
    assert!(until(g, 4000, |g| field(g, "combat").split(':').nth(1) != Some("player")), "{}", field(g, "combat"));
    my_turn(g);
    game
}

#[test]
fn the_computers_healer_walks_to_an_ally_that_is_down() {
    if !start("the_computers_healer_walks_to_an_ally_that_is_down") {
        return;
    }
    // Cure Wounds (Touch), five tiles off: up to Fen and healed.
    let tmp = Scratch::new("touch");
    let mut game = kit_and_fen(&tmp, &[("cure-wounds", 1), ("spare-the-dying", 0)], 6);
    let g = &mut game;
    let (a, b) = (tile_of(g, "kit"), tile_of(g, "fen"));
    assert!((a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 1, "kit at {a:?}, fen at {b:?}: {}", log(g));
    assert!(companion_hp(g, "fen") > 0 && log(g).contains("Cure Wounds"), "{}", log(g));
    // Too far to touch this turn (ten tiles, six to walk), in range of Spare the Dying's 15 feet: stable.
    let tmp = Scratch::new("spared");
    let mut game = kit_and_fen(&tmp, &[("cure-wounds", 1), ("spare-the-dying", 0)], 9);
    let g = &mut game;
    assert!(log(g).contains("Spare the Dying") && log(g).contains("is stable") && !log(g).contains("Cure Wounds"), "{}", log(g));
    // Healing Word reaches from where Kit stands, with the bonus action.
    let tmp = Scratch::new("word");
    let mut game = kit_and_fen(&tmp, &[("healing-word", 1), ("cure-wounds", 1)], 6);
    let g = &mut game;
    assert!(companion_hp(g, "fen") > 0 && log(g).contains("Healing Word") && !log(g).contains("Cure Wounds"), "{}", log(g));
}

#[test]
fn a_devils_chain_and_a_bulettes_leap_move_whom_they_say() {
    if !start("a_devils_chain_and_a_bulettes_leap_move_whom_they_say") {
        return;
    }
    let of = |b: &StatBlock, at: (i32, i32)| {
        let tmp = Scratch::new("moved");
        let mut game = meadow(&tmp, at, [(1, 1), (1, 12)], b);
        my_turn(&mut game);
        let t = field(&game, "tile");
        let x: i32 = t.trim_matches(['(', ')']).split(',').next().unwrap().parse().unwrap();
        // (Prone, the hero is up again as their turn begins.)
        let l = log(&mut game);
        (x - at.0, l.contains("Restrained") || l.contains("Prone"), l)
    };
    // "If the target is Large or smaller, the devil moves the target up to 30 feet straight toward itself": the chain binds any.
    let mut devil = acts_like("chain-devil", "Conjure Infernal Chain", 99);
    let (moved, held, l) = of(&devil, (4, 6));
    assert_eq!((moved, held), (6, true), "{l}");
    assert_eq!(devil.actions[0].push_size, Some(Size::Large));
    devil.actions[0].push_size = Some(Size::Small);
    let (moved, held, l) = of(&devil, (4, 6));
    assert_eq!((moved, held), (0, true), "too large to be moved: {l}");
    // "Success: Half damage, and the target is pushed 5 feet straight away from the bulette."
    let (moved, prone, l) = of(&acts_like("bulette", "Deadly Leap", 0), (11, 6));
    assert_eq!((moved, prone), (-1, false), "{l}");
    let (moved, prone, l) = of(&acts_like("bulette", "Deadly Leap", 99), (11, 6));
    assert_eq!((moved, prone), (0, true), "{l}");
}

#[test]
fn few_hit_points_are_the_end_before_a_bow_and_a_glare() {
    if !start("few_hit_points_are_the_end_before_a_bow_and_a_glare") {
        return;
    }
    // "If the creature has 100 Hit Points or fewer, it dies. It otherwise takes 24 (4d8 + 6) Piercing damage plus ...": the hero has
    // 1000; the guards, when the solar sees nobody else, 100.
    let tmp = Scratch::new("bow");
    let mut game = meadow(&tmp, (12, 6), [(12, 7), (12, 8)], &StatBlock { senses: Default::default(), ..acts_like("solar", "Slaying Bow", 99) });
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    my_turn(g);
    assert!(said(g, "Alex", "DEX") == 1 && g.world.hero.hp < Some(1000) && !log(g).contains(" dies"), "{}", log(g));
    g.console_command(r#"apply_condition("player", "invisible", 600)"#);
    next_turn(g);
    assert!(log(g).contains("100 HP | Kit dies") || log(g).contains("100 HP | Fen dies"), "{}", log(g));

    // "one Frightened creature ... If the target has 20 Hit Points or fewer, it drops to 0 Hit Points. Otherwise ... 3d8".
    for (hp, frightened) in [(20, true), (21, true), (20, false)] {
        let tmp = Scratch::new("glare");
        let mut game = meadow(&tmp, (12, 6), [(1, 1), (1, 12)], &StatBlock { speed_ft: 0, ..acts_like("sea-hag", "Death Glare", 99) });
        let g = &mut game;
        g.turn_command("ai kit on");
        g.turn_command("ai fen on");
        my_turn(g);
        assert!(!log(g).contains("Death Glare"), "nobody is frightened: {}", log(g));
        g.world.hero.hp = Some(hp);
        g.console_command(r#"heal_character("player", 0)"#);
        if frightened {
            g.console_command(r#"apply_condition("player", "frightened", 600)"#);
        }
        frames(g, 2);
        g.turn_command("end");
        assert!(until(g, 2000, |g| g.world.hero.hp != Some(hp) || field(g, "combat").split(':').nth(1) == Some("player")), "{}", field(g, "combat"));
        let l = log(g);
        match (hp, frightened) {
            (20, true) => assert!(g.world.hero.hp == Some(0) && l.contains("falls unconscious") && !l.contains("failed, ") && !l.contains("massive"), "{l}"),
            (21, true) => assert!(l.contains("WIS") && g.world.hero.hp < Some(21), "{l}"),
            _ => assert!(g.world.hero.hp > Some(0) && !l.contains("Death Glare"), "{l}"),
        }
    }
    let falls = |id: &str| acts_like(id, if id == "solar" { "Slaying Bow" } else { "Death Glare" }, 1).actions[0].kill_falls;
    assert_eq!((falls("solar"), falls("sea-hag")), (false, true));
    assert!(!SpellPart::Kill { hp: 20, falls: true }.gates());
}
