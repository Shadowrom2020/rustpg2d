//! The engine's pieces for the *later* spells (ROADMAP, SRD 5.2.1 part 10), each cast in a fight on a scratch copy
//! of the example, in a test room: forced movement (`SpellPart::Push`, `Buff::Compelled`: Thunderwave's push,
//! Telekinesis' pull, Irresistible Dance), a choice made at casting (`SpellPart::Mode`: Chromatic Orb's cold, the
//! Cast window asking for it), a creature-type filter (`SpellPart::Only`: Animal Friendship only on a beast), a kill
//! by hit points (`SpellPart::Kill`: Power Word Kill), a boon on the caster of an area spell (`on_caster`: Detect
//! Evil and Good), a repeat at the start of the target's turns (`Repeat.start`: Searing Smite's burning) and a boon
//! that answers a melee hit (`Buff::Retaliate`: Fire Shield); then a trip to another map and back to a marked place
//! (`SpellPart::Travel`: Word of Recall), a summon whose numbers grow with the slot (`SummonScale`: Giant Insect), a
//! barrier against spells from outside (`Lasting.ward`: Globe of Invulnerability) and advantage on saves
//! (`Buff::Advantage`: Holy Aura). The foes' saves and armor are made poor (every ability 1, AC 1) so the dice don't
//! decide what is checked.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::skills::SpellPart;
use rustpg_engine::srd::{Abilities, Ability, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room: the hero at 3,6, a goblin beside them at 4,6, two giant rats at 10,6 and 10,7; the hero a `class`
/// of level `level` with `spells` known and prepared, hit points to spare; the goblin with 300 hit points, the rats
/// with `hp`.
pub(crate) fn room(tmp: &Scratch, class: &str, level: u32, spells: &[&str], hp: i32) -> Game {
    room_with(tmp, class, level, spells, hp, |_| {})
}

/// [`room`] with the project changed first (`tweak`: a creature's spells, a spell of the test's own).
pub fn room_with(tmp: &Scratch, class: &str, level: u32, spells: &[&str], hp: i32, tweak: impl FnOnce(&mut Project)) -> Game {
    room_prep(tmp, class, level, spells, hp, tweak, "", |_| {})
}

/// [`room_with`] and the hero made ready: `save` adds fields to the save it starts from (gear worn before the fight
/// starts, which the foes in sight start at once), `prep` runs before `start_combat()`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn room_prep(tmp: &Scratch, class: &str, level: u32, spells: &[&str], hp: i32, tweak: impl FnOnce(&mut Project), save: &str, prep: impl FnOnce(&mut Game)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("spellroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x, y) in [("goblin", "Gob", 4, 6), ("giant-rat", "RatA", 10, 6), ("giant-rat", "RatB", 10, 7)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/spellroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"spellroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0){save})");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "goblin" || c.id == "giant-rat") {
        let s = c.stats.get_or_insert_with(StatBlock::default);
        s.abilities = Abilities([1; 6]);
        s.ac = 1;
        s.hp = if c.id == "goblin" { 300 } else { hp };
    }
    tweak(&mut project);
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "spellroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: class.into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = level;
    // (STR 16, INT, WIS and CHA 20: a spell save DC the foes' 1s never meet; CON 30 keeps concentration.)
    game.world.person.abilities = Abilities([16, 12, 30, 20, 20, 20]);
    game.world.hero.slots_spent = [0; 9];
    game.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    game.world.hero.prepared = spells.iter().map(|s| s.to_string()).collect();
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game.console_command(r#"give_item("component-pouch", 1)"#);
    frames(&mut game, 3);
    prep(&mut game);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    game
}

/// Plays on until it is the hero's turn (the foes' AI plays theirs).
pub(crate) fn my_turn(game: &mut Game) {
    assert!(until(game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-"), "the hero's turn: {}", field(game, "combat"));
}

/// The hero ends the turn and the next one comes.
pub(crate) fn next_turn(game: &mut Game) {
    assert_eq!(game.turn_command("end"), "ok");
    frames(game, 2);
    my_turn(game);
}

pub fn log(game: &mut Game) -> String {
    game.turn_command("log 40")
}

/// The status's `npc_effects=[…]` whole (its entries hold spaces).
pub(crate) fn npc_effects(game: &Game) -> String {
    let status = game.status();
    let at = status.find("npc_effects=[").map(|i| i + "npc_effects=[".len()).unwrap_or(status.len());
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// The rows of the open fight menu (`turn menu`: `kind[0:label | >1:label…]`).
pub(crate) fn menu_rows(game: &mut Game) -> Vec<String> {
    let menu = game.turn_command("menu");
    menu.trim_start_matches(|c: char| c != '[').trim_matches(|c| c == '[' || c == ']').split(" | ").map(|r| r.trim_start_matches('>').to_string()).collect()
}

/// The number of the menu's row holding `what`.
pub(crate) fn row_of(game: &mut Game, what: &str) -> usize {
    let rows = menu_rows(game);
    rows.iter().find(|r| r.contains(what)).and_then(|r| r.split(':').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no row {what}: {rows:?}"))
}

#[test]
fn forced_movement_pushes_pulls_and_makes_a_foe_dance() {
    if !crate::common::start("spell_pieces::forced_movement_pushes_pulls_and_makes_a_foe_dance", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_push");
    let mut game = room(&tmp, "wizard", 11, &["thunderwave", "telekinesis", "irresistible-dance"], 300);
    my_turn(&mut game);
    // Thunderwave: the goblin beside the hero fails its save and is pushed 10 ft away.
    assert_eq!(game.turn_command("cast thunderwave Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("pushed 10 ft"), "{l}");
    next_turn(&mut game);
    // Telekinesis toward the caster: the goblin, pushed away, is pulled back up to 30 ft and held (Restrained for a
    // round).
    assert_eq!(game.turn_command("cast telekinesis Gob mode toward_you"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("[Toward you]") && l.contains("pulled"), "{l}");
    next_turn(&mut game);
    // Irresistible Dance: on its turn the rat spends its movement dancing in place.
    assert_eq!(game.turn_command("cast irresistible-dance RatB"), "ok");
    frames(&mut game, 4);
    assert!(npc_effects(&game).contains("buff:irresistible-dance"), "{}", npc_effects(&game));
    next_turn(&mut game);
    let l = log(&mut game);
    assert!(l.contains("dances"), "{l}");
}

#[test]
fn a_spell_is_cast_in_the_mode_the_cast_window_asks_for() {
    if !crate::common::start("spell_pieces::a_spell_is_cast_in_the_mode_the_cast_window_asks_for", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_mode");
    let mut game = room(&tmp, "wizard", 5, &["chromatic-orb"], 300);
    my_turn(&mut game);
    // The Cast window: Chromatic Orb, then its damage type.
    assert_eq!(game.turn_command("action magic"), "ok");
    let k = row_of(&mut game, "Chromatic Orb");
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    assert!(game.turn_command("menu").starts_with("mode["), "{}", game.turn_command("menu"));
    let rows = menu_rows(&mut game);
    for m in ["Acid", "Cold", "Fire", "Lightning", "Poison", "Thunder"] {
        assert!(rows.iter().any(|r| r.contains(m)), "{m}: {rows:?}");
    }
    let k = row_of(&mut game, "Cold");
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    // (Aimed now: the spell goes at the goblin.)
    assert_eq!(game.turn_command("cast chromatic-orb Gob mode cold"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Chromatic Orb [Cold]"), "{l}");
    // The next spell starts at the first mode again.
    next_turn(&mut game);
    assert_eq!(game.turn_command("cast chromatic-orb Gob"), "ok");
    frames(&mut game, 4);
    assert!(log(&mut game).contains("Chromatic Orb [Acid]"), "{}", log(&mut game));
}

#[test]
fn animal_friendship_charms_only_a_beast() {
    if !crate::common::start("spell_pieces::animal_friendship_charms_only_a_beast", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_only");
    let mut game = room(&tmp, "druid", 5, &["animal-friendship"], 300);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast animal-friendship Gob"), "Not a creature this spell works on");
    assert_eq!(game.turn_command("cast animal-friendship RatA"), "ok");
    frames(&mut game, 4);
    assert!(npc_effects(&game).contains("charmed"), "{} | {}", npc_effects(&game), log(&mut game));
}

/// `NoReturn { at_once }` in a spell cast in a fight, for some creature types only: the others stay, whoever is taken leaves the fight,
/// and it ends when nobody else is left to fight.
#[test]
fn gone_at_once_takes_only_its_types() {
    if !crate::common::start("spell_pieces::gone_at_once_takes_only_its_types", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_gone");
    let mut game = room_with(&tmp, "wizard", 17, &["exile"], 300, |p| {
        let mut d = p.db.spell("maze").unwrap().clone();
        (d.id, d.name, d.level, d.concentration) = ("exile".into(), "Exile".into(), 5, false);
        d.parts = vec![SpellPart::Save { ability: Ability::Wis, half: false, fought: false }, SpellPart::NoReturn { types: vec!["beast".into()], at_once: true }];
        p.db.spells.push(d);
        p.db.reindex();
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast exile Gob"), "ok", "{}", log(g));
    frames(g, 4);
    assert!(g.status().contains("-Gob:"), "no beast: {}", g.status());
    for rat in ["RatA", "RatB"] {
        next_turn(g);
        assert_eq!(g.turn_command(&format!("cast exile {rat}")), "ok", "{}", log(g));
        frames(g, 4);
        assert!(g.status().contains(&format!("-{rat}x:")), "out of the fight: {}", g.status());
        assert_ne!(field(g, "combat"), "off");
    }
    assert!(log(g).contains("doesn't come back"), "{}", log(g));
    g.console_command(r#"heal_character("Gob", -9999)"#);
    assert!(until(g, 400, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
}

/// Every wall that stands cast again on the very tiles of the caster's earlier one: that one goes, the new one stands there whole.
#[test]
fn a_wall_cast_again_on_its_own_tiles_stands() {
    if !crate::common::start("spell_pieces::a_wall_cast_again_on_its_own_tiles_stands", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_walls");
    let walls = ["wall-of-stone", "wall-of-force", "wall-of-ice", "wall-of-fire", "blade-barrier", "wall-of-thorns", "wind-wall", "prismatic-wall", "forcecage"];
    let mut game = room(&tmp, "wizard", 20, &walls, 5000);
    let g = &mut game;
    g.console_command(r#"give_item("ruby-dust", 90)"#);
    let tiles = |g: &Game, id: &str| field(g, "areas").split(id).nth(1).and_then(|a| a.split(':').nth(1)?.parse::<u32>().ok()).unwrap_or(0);
    for id in walls {
        my_turn(g);
        g.world.hero.slots_spent = [0; 9];
        assert_eq!(g.turn_command(&format!("cast {id} 5 3")), "ok", "{id}: {}", log(g));
        frames(g, 4);
        let first = tiles(g, id);
        next_turn(g);
        g.world.hero.slots_spent = [0; 9];
        assert_eq!(g.turn_command(&format!("cast {id} 5 3")), "ok", "{id} again: {}", log(g));
        frames(g, 4);
        let again = field(g, "areas");
        println!("{id}: {first} tiles, then {again}");
        assert!(first > 0 && tiles(g, id) == first, "{id}: {first} tiles, then {again}");
        next_turn(g);
    }
}

#[test]
fn power_word_kill_kills_at_100_hit_points_and_hurts_above() {
    if !crate::common::start("spell_pieces::power_word_kill_kills_at_100_hit_points_and_hurts_above", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_kill");
    let mut game = room(&tmp, "wizard", 17, &["power-word-kill"], 100);
    my_turn(&mut game);
    // The goblin's 300 hit points: 12d12 psychic damage, no death.
    assert_eq!(game.turn_command("cast power-word-kill Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    let status = game.status();
    let gob = status.split_whitespace().find(|w| w.starts_with("-Gob:")).unwrap_or_else(|| panic!("{status}"));
    let hp: i32 = gob["-Gob:".len()..].split('/').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    assert!(hp > 0 && hp < 300, "hurt, alive: {gob} | {l}");
    next_turn(&mut game);
    // A rat's 100: it dies. (A level-17 wizard has one 9th-level slot: given back for the test.)
    game.world.hero.slots_spent = [0; 9];
    assert_eq!(game.turn_command("cast power-word-kill RatA"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Giant Rat: 100 HP"), "{l}");
    assert!(game.status().contains("RatAx:0/100"), "the rat is out of the fight at 0 HP: {}", game.status());
}

#[test]
fn detect_evil_and_good_lands_on_the_caster() {
    if !crate::common::start("spell_pieces::detect_evil_and_good_lands_on_the_caster", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_detect");
    let mut game = room(&tmp, "cleric", 5, &["detect-evil-and-good"], 300);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast detect-evil-and-good"), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "effects").contains("buff:detect-evil-and-good"), "on the hero: {}", field(&game, "effects"));
    assert!(!npc_effects(&game).contains("detect-evil-and-good"), "not on the goblin beside: {}", npc_effects(&game));
}

#[test]
fn searing_smite_burns_at_the_start_of_the_targets_turns() {
    if !crate::common::start("spell_pieces::searing_smite_burns_at_the_start_of_the_targets_turns", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_searing");
    let mut game = room(&tmp, "paladin", 5, &["searing-smite"], 300);
    my_turn(&mut game);
    let mut asked = false;
    for _ in 0..12 {
        if game.turn_command("attack Gob strike") != "ok" {
            next_turn(&mut game);
            continue;
        }
        if until(&mut game, 60, |g| field(g, "react").contains("smite_spell")) {
            asked = true;
            break;
        }
    }
    assert!(asked, "no hit in twelve turns: {}", log(&mut game));
    let k = row_of(&mut game, "Searing Smite");
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 4);
    assert!(log(&mut game).contains("Searing Smite (slot 1) +"), "{}", log(&mut game));
    assert!(npc_effects(&game).contains("buff:searing-smite"), "the burning stays on the goblin: {}", npc_effects(&game));
    // The goblin's turn: it burns first, then saves (its CON 1 fails).
    next_turn(&mut game);
    let l = log(&mut game);
    let at = l.rfind("Searing Smite (slot 1) +").unwrap_or(0);
    assert!(l[at..].matches("Searing Smite").count() >= 2, "a burning at the start of the goblin's turn: {l}");
}

#[test]
fn fire_shield_burns_a_melee_attacker() {
    if !crate::common::start("spell_pieces::fire_shield_burns_a_melee_attacker", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_shield");
    let mut game = room(&tmp, "wizard", 7, &["fire-shield"], 300);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast fire-shield mode chill_shield"), "ok");
    frames(&mut game, 4);
    assert!(log(&mut game).contains("Fire Shield [Chill shield]"), "{}", log(&mut game));
    assert!(field(&game, "effects").contains("buff:fire-shield"), "{}", field(&game, "effects"));
    // The goblin beside the hero strikes until it hits: the shield answers.
    let mut burnt = false;
    for _ in 0..10 {
        next_turn(&mut game);
        if log(&mut game).split(" | ").any(|x| x.contains(": Fire Shield ") && !x.contains("[")) {
            burnt = true;
            break;
        }
    }
    assert!(burnt, "the attacker takes 2d8 cold: {}", log(&mut game));
}

#[test]
fn a_travel_spell_takes_the_party_away_and_word_of_recall_brings_it_back() {
    if !crate::common::start("spell_pieces::a_travel_spell_takes_the_party_away_and_word_of_recall_brings_it_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_travel");
    let mut game = room(&tmp, "cleric", 13, &["word-of-recall", "trip"], 300);
    // (A creator's own travel spell: Teleport with one place of its own, the harbour's first spawn point; the village would play its intro.)
    let mut trip = game.project.db.spell("teleport").cloned().expect("teleport");
    trip.id = "trip".into();
    trip.name = "Trip".into();
    trip.parts = vec![rustpg_engine::skills::SpellPart::Travel { places: vec![rustpg_engine::skills::SpellPlace { name: "The harbour".into(), map: "harbour".into(), spawn: String::new() }], mark: false, marked: false }];
    game.project.db.spells.push(trip);
    my_turn(&mut game);
    // Word of Recall marks the test room as its sanctuary.
    assert_eq!(game.turn_command("cast word-of-recall mode make_this_place_the_sanctuary"), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "spell_marks").starts_with("word-of-recall>spellroom@"), "{}", field(&game, "spell_marks"));
    // (In a fight a travel spell of one action only moves the caster on the map: the trip waits for the fight's end.)
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 600, |g| field(g, "combat") == "off"), "the fight over: {}", game.status());
    // The trip asks where to go in the action bar's list, and the party goes.
    game.world.hero.slots_spent = [0; 9];
    let mut cast = false;
    for _ in 0..600 {
        if game.cast_spell("trip") {
            cast = true;
            break;
        }
        frames(&mut game, 1);
    }
    assert!(cast, "the trip: {}", game.status());
    frames(&mut game, 2);
    game.bar_pick_row(0);
    assert!(until(&mut game, 600, |g| field(g, "map") == "harbour" && !g.fading()), "in the harbour: {}", game.status());
    // Outside the fight Word of Recall asks for its mode in the action bar's list, and takes the hero back to the
    // marked spot.
    game.world.hero.slots_spent = [0; 9];
    // (Once the arrival has played: map events keep the hero busy for a moment.)
    let mut cast = false;
    for _ in 0..600 {
        if game.cast_spell("word-of-recall") {
            cast = true;
            break;
        }
        frames(&mut game, 1);
    }
    assert!(cast, "Word of Recall outside the fight: {}", game.status());
    frames(&mut game, 2);
    game.bar_pick_row(0);
    assert!(until(&mut game, 600, |g| field(g, "map") == "spellroom" && !g.fading()), "back in the test room: {}", game.status());
    assert_eq!(field(&game, "tile"), "(3,6)", "on the marked spot: {}", field(&game, "spell_marks"));
}

#[test]
fn a_giant_insect_grows_with_the_slot() {
    if !crate::common::start("spell_pieces::a_giant_insect_grows_with_the_slot", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_insect");
    let mut game = room(&tmp, "druid", 11, &["giant-insect"], 300);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast giant-insect 5 7 slot 4 mode spider"), "ok");
    frames(&mut game, 4);
    let at4 = field(&game, "summons");
    assert!(at4.contains("giant-insect-spider:30/30") && at4.contains(":ac15:") && at4.ends_with("x2"), "slot 4: {at4}");
    next_turn(&mut game);
    // Slot 6: 20 hit points more, AC 2 more, 2 more damage a hit, three attacks; the slot-4 spider is gone with
    // its concentration.
    assert_eq!(game.turn_command("cast giant-insect 5 8 slot 6 mode spider"), "ok");
    frames(&mut game, 4);
    let at6 = field(&game, "summons");
    assert!(at6.contains("giant-insect-spider:50/50") && at6.contains(":ac17:") && at6.contains("(1d6+7+2)x3"), "slot 6: {at6}");
    assert!(!at6.contains("30/30"), "one spider: {at6}");
}

#[test]
fn the_globe_stops_a_spell_from_outside_and_holy_aura_gives_advantage_on_saves() {
    if !crate::common::start("spell_pieces::the_globe_stops_a_spell_from_outside_and_holy_aura_gives_advantage_on_saves", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_globe");
    let mut game = room(&tmp, "wizard", 17, &["globe-of-invulnerability", "magic-missile", "holy-aura"], 300);
    // (The goblin held where it stands: it stays in the globe.)
    game.console_command(r#"apply_condition("Gob", "paralyzed", 0)"#);
    frames(&mut game, 3);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast globe-of-invulnerability"), "ok");
    frames(&mut game, 4);
    // The hero walks out of the globe and, next turn, sends Magic Missile at the goblin inside: no effect, the log
    // names the globe.
    assert_eq!(game.turn_command("move 3 10"), "ok");
    frames(&mut game, 30);
    next_turn(&mut game);
    assert_eq!(game.turn_command("cast magic-missile Gob"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    let l = l.rsplit("Magic Missile (slot 1)").next().unwrap_or_default().to_string();
    assert!(l.contains("Goblin Archer: no effect (Globe of Invulnerability)"), "{l}");
    next_turn(&mut game);
    // Holy Aura: the hero's saves with advantage.
    assert_eq!(game.turn_command("cast holy-aura player"), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "effects").contains("buff:holy-aura"), "{}", field(&game, "effects"));
    let rec = game.world.check("con", 10, rustpg_engine::srd::Mode::Normal, true).expect("a save");
    assert_eq!(rec.mode, rustpg_engine::srd::Mode::Advantage, "{rec:?}");
}

/// A status field whose value holds spaces up to its closing bracket (`combat=…[…]`, `foes=[…]`).
fn bracketed(game: &Game, key: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {key}=")).map(|i| i + key.len() + 2).unwrap_or(status.len());
    status[at..].split_inclusive(']').next().unwrap_or_default().to_string()
}

/// Holds a foe where it stands (paralyzed: its saves on Strength and Dexterity fail).
fn hold(game: &mut Game, name: &str) {
    game.console_command(&format!(r#"apply_condition("{name}", "paralyzed", 0)"#));
    frames(game, 3);
}

/// Rats of 10 ft a turn (two tiles), which come at the hero slowly.
fn slow_rats(p: &mut Project) {
    for c in p.db.characters.iter_mut().filter(|c| c.id == "giant-rat") {
        c.stats.get_or_insert_with(StatBlock::default).speed_ft = 10;
    }
}

/// A foe's tile from the status's `foes=["NAME:HP/MAX@X,Y", …]`.
pub(crate) fn foe_tile(game: &Game, name: &str) -> (i32, i32) {
    let foes = bracketed(game, "foes");
    let at = foes.trim_matches(&['[', ']'][..]).split(", ").map(|f| f.trim_matches('"')).find(|f| f.starts_with(&format!("{name}:"))).and_then(|f| f.split('@').nth(1)).unwrap_or_else(|| panic!("no foe {name}: {foes}"));
    let mut xy = at.split(',').map(|n| n.parse::<i32>().unwrap_or(-1));
    (xy.next().unwrap_or(-1), xy.next().unwrap_or(-1))
}

/// A stat block's innate spell, at will or `per_day` times.
pub fn innate(spell: &str, level: u32, per_day: u32) -> rustpg_engine::srd::statblock::StatSpell {
    ron::from_str(&format!("(spell: \"{spell}\", level: {level}, innate: true, per_day: {per_day})")).expect("a stat spell")
}

#[test]
fn teleport_in_a_fight_moves_the_caster_to_the_chosen_square_within_range_and_refuses_one_outside() {
    if !crate::common::start("spell_pieces::teleport_in_a_fight_moves_the_caster_to_the_chosen_square_within_range_and_refuses_one_outside", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_hop");
    let mut game = room(&tmp, "wizard", 13, &["teleport"], 300);
    my_turn(&mut game);
    // Teleport's range is 10 ft: a square 4 tiles away is refused with a line, one with someone on it too; the
    // fight goes on where it was.
    assert_eq!(game.turn_command("cast teleport 3 10"), "Out of range");
    assert_eq!(game.turn_command("cast teleport 4 6"), "Not a free square");
    assert_eq!(field(&game, "tile"), "(3,6)");
    // A free square 2 tiles away: the hero stands there, still in the fight on the same map.
    assert_eq!(game.turn_command("cast teleport 3 8"), "ok");
    frames(&mut game, 4);
    assert_eq!(field(&game, "tile"), "(3,8)", "{}", log(&mut game));
    assert_eq!(field(&game, "map"), "spellroom");
    assert_ne!(field(&game, "combat"), "off");
}

#[test]
fn a_monster_hops_with_misty_step_to_reach_the_hero() {
    if !crate::common::start("spell_pieces::a_monster_hops_with_misty_step_to_reach_the_hero", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_monster_hop");
    // (The rats cast Misty Step: a bonus action, 30 ft; seven tiles from the hero, out of a melee rat's reach.)
    let mut game = room_with(&tmp, "wizard", 3, &[], 300, |p| {
        for c in p.db.characters.iter_mut().filter(|c| c.id == "giant-rat") {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            s.spellcasting.get_or_insert_with(Default::default).spells = vec![innate("misty-step", 2, 3)];
            // (Slow rats: 10 ft a turn, which no walk brings beside the hero.)
            s.speed_ft = 10;
        }
    });
    my_turn(&mut game);
    let l = log(&mut game);
    assert!(l.contains("Misty Step"), "{l}");
    let (x, y) = foe_tile(&game, "RatA");
    let (bx, by) = foe_tile(&game, "RatB");
    assert!([(x - 3).abs().max((y - 6).abs()), (bx - 3).abs().max((by - 6).abs())].contains(&1), "a rat stepped beside the hero: RatA {x},{y} RatB {bx},{by}\n{l}");
}

#[test]
fn ice_knife_hits_and_bursts_on_the_target_and_its_neighbour() {
    if !crate::common::start("spell_pieces::ice_knife_hits_and_bursts_on_the_target_and_its_neighbour", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_ice_knife");
    let mut game = room(&tmp, "wizard", 5, &["ice-knife"], 300);
    hold(&mut game, "RatA");
    hold(&mut game, "RatB");
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast ice-knife RatA slot 2"), "ok");
    frames(&mut game, 6);
    let l = log(&mut game);
    let l = l.rsplit("Ice Knife").next().unwrap_or_default().to_string();
    // The attack roll, then a Dexterity save for the target and for the rat beside it (3d6 cold at slot 2).
    assert!(l.contains("vs AC"), "{l}");
    assert_eq!(l.matches("Giant Rat: DEX ").count(), 2, "{l}");
    assert_eq!(l.matches(": DEX ").count(), 2, "no one else: {l}");
}

#[test]
fn time_stop_gives_the_caster_turns_in_a_row_until_it_touches_a_foe() {
    if !crate::common::start("spell_pieces::time_stop_gives_the_caster_turns_in_a_row_until_it_touches_a_foe", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_time_stop");
    let mut game = room(&tmp, "wizard", 17, &["time-stop", "magic-missile"], 300);
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast time-stop"), "ok");
    frames(&mut game, 4);
    assert!(bracketed(&game, "combat").contains("player*stop"), "{}", bracketed(&game, "combat"));
    // The next turn is the hero's again, with no one else's between.
    let round = field(&game, "combat").split(':').next().unwrap_or_default().to_string();
    assert_eq!(game.turn_command("end"), "ok");
    frames(&mut game, 2);
    assert_eq!(field(&game, "combat").split(':').nth(1), Some("player"), "{}", field(&game, "combat"));
    assert_eq!(field(&game, "combat").split(':').next().unwrap_or_default(), round, "no new round");
    assert!(log(&mut game).contains("another turn, time stopped"));
    // A spell at the goblin ends it.
    assert_eq!(game.turn_command("cast magic-missile Gob"), "ok");
    frames(&mut game, 4);
    assert!(log(&mut game).contains("time flows again"));
    assert!(!bracketed(&game, "combat").contains("*stop"), "{}", bracketed(&game, "combat"));
}

#[test]
fn forcecage_holds_the_one_inside_and_pushes_out_who_stands_on_its_bars() {
    if !crate::common::start("spell_pieces::forcecage_holds_the_one_inside_and_pushes_out_who_stands_on_its_bars", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_forcecage");
    let mut game = room(&tmp, "wizard", 13, &["forcecage"], 300);
    game.console_command(r#"give_item("ruby-dust", 30)"#);
    frames(&mut game, 2);
    hold(&mut game, "RatB");
    my_turn(&mut game);
    // (RatA walks up to the hero on its turns: the cage comes down round it where it stands.)
    let a = foe_tile(&game, "RatA");
    assert_eq!(game.turn_command(&format!("cast forcecage {} {}", a.0, a.1)), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "areas").contains("forcecage:8:") && field(&game, "areas").contains("+8cage"), "{}", field(&game, "areas"));
    assert_eq!(game.world.item_count("ruby-dust"), 0, "the dust is used up");
    // RatB stood where the bars came down: pushed out. RatA stays in the cage through its turns.
    next_turn(&mut game);
    next_turn(&mut game);
    assert_eq!(foe_tile(&game, "RatA"), a, "{}", log(&mut game));
}

#[test]
fn a_moving_wall_of_water_sweeps_the_foes_along() {
    if !crate::common::start("spell_pieces::a_moving_wall_of_water_sweeps_the_foes_along", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_walls");
    // (Tsunami takes a minute to cast: a creator's own copy cast with an action.)
    let mut game = room_with(&tmp, "druid", 17, &["wave"], 300, |p| {
        let mut wave = p.db.spell("tsunami").cloned().expect("tsunami");
        wave.id = "wave".into();
        wave.casting = rustpg_engine::skills::SpellCast::Action;
        p.db.spells.push(wave);
    });
    hold(&mut game, "RatA");
    hold(&mut game, "RatB");
    my_turn(&mut game);
    // The wall rises across the aim, on the rats, then moves 50 ft (10 tiles) away from the hero at the start of the
    // hero's next turn, sweeping them along to its far side.
    assert_eq!(game.turn_command("cast wave 10 6"), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "areas").contains("wave:"), "{}", field(&game, "areas"));
    let before = foe_tile(&game, "RatA");
    next_turn(&mut game);
    let l = log(&mut game);
    assert!(l.contains("moves"), "{l}");
    let after = foe_tile(&game, "RatA");
    assert!(after.0 > before.0, "RatA swept on: {before:?} -> {after:?}\n{l}");
}

#[test]
fn a_prismatic_wall_harms_the_foes_who_pass_through_it() {
    if !crate::common::start("spell_pieces::a_prismatic_wall_harms_the_foes_who_pass_through_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_prismatic");
    let mut game = room_with(&tmp, "wizard", 17, &["prismatic-wall"], 300, slow_rats);
    my_turn(&mut game);
    // A wall 30 ft long across the way to the rats: it stops no one, but the rats walking through it to the hero
    // save against its layers.
    assert_eq!(game.turn_command("cast prismatic-wall 7 6"), "ok");
    frames(&mut game, 4);
    assert!(field(&game, "areas").contains("prismatic-wall:6:"), "{}", field(&game, "areas"));
    next_turn(&mut game);
    let l = log(&mut game);
    let after = l.rsplit("Prismatic Wall").next().unwrap_or_default();
    assert!(after.contains("RatA: DEX") || after.contains("RatB: DEX") || l.contains("Rat") && l.contains("DEX"), "{l}");
    assert!(foe_tile(&game, "RatA").0 < 7 || foe_tile(&game, "RatB").0 < 7, "a rat passed: {}", field(&game, "foes"));
}

#[test]
fn levitate_lifts_a_foe_out_of_reach_and_reverse_gravity_drops_them_when_it_ends() {
    if !crate::common::start("spell_pieces::levitate_lifts_a_foe_out_of_reach_and_reverse_gravity_drops_them_when_it_ends", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_levitate");
    let mut game = room(&tmp, "wizard", 13, &["reverse-gravity", "levitate"], 300);
    hold(&mut game, "RatA");
    hold(&mut game, "RatB");
    my_turn(&mut game);
    // Reverse Gravity round the far wall: the rats fall up (their Dexterity of 1 fails); the hero is out of its reach.
    assert_eq!(game.turn_command("cast reverse-gravity 15 6"), "ok");
    frames(&mut game, 4);
    assert!(npc_effects(&game).matches("buff:reverse-gravity").count() >= 2, "{}", npc_effects(&game));
    next_turn(&mut game);
    // Levitate on the goblin beside the hero: concentration moves to it, the rats fall 100 ft (10d6).
    assert_eq!(game.turn_command("cast levitate Gob mode a_foe"), "ok");
    frames(&mut game, 4);
    let l = log(&mut game);
    assert!(l.contains("Giant Rat: falls,"), "{l}");
    // The goblin hangs in the air: next turn a melee blow can't reach it.
    next_turn(&mut game);
    let a = game.turn_command("attack Gob strike");
    assert!(a.contains("Out of reach: it hangs in the air"), "{a}");
}

#[test]
fn magic_circle_keeps_the_chosen_kind_out() {
    if !crate::common::start("spell_pieces::magic_circle_keeps_the_chosen_kind_out", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_circle");
    // (The rats are undead here; Magic Circle takes a minute to cast: a creator's copy cast with an action.)
    let mut game = room_with(&tmp, "wizard", 5, &["ring"], 300, |p| {
        let mut ring = p.db.spell("magic-circle").cloned().expect("magic circle");
        ring.id = "ring".into();
        ring.casting = rustpg_engine::skills::SpellCast::Action;
        ring.costly = None;
        p.db.spells.push(ring);
        for c in p.db.characters.iter_mut().filter(|c| c.id == "giant-rat") {
            c.stats.get_or_insert_with(StatBlock::default).creature_type = "undead".into();
        }
        slow_rats(p);
    });
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast ring 3 6 mode undead"), "ok");
    frames(&mut game, 4);
    next_turn(&mut game);
    next_turn(&mut game);
    // The rats came as near as the circle lets them: outside its edge, two tiles from the hero, and no bite.
    let l = log(&mut game);
    for r in ["RatA", "RatB"] {
        let (x, y) = foe_tile(&game, r);
        assert!((x - 3).abs().max((y - 6).abs()) >= 2, "{r} at {x},{y}: {l}");
    }
    assert!(!l.contains("Giant Rat > Alex"), "{l}");
}

/// Gives, equips and attunes item `id` (put into its slot directly: the console's `equip` goes through the action
/// runner, which the test room leaves waiting).
fn wear(game: &mut Game, id: &str) {
    game.console_command(&format!(r#"give_item("{id}", 1)"#));
    frames(game, 2);
    game.console_command(&format!(r#"attune("{id}")"#));
    let stack = game.world.hero.inventory.slots.iter_mut().find(|s| s.as_ref().is_some_and(|s| s.item == id)).and_then(|s| s.take());
    assert!(stack.is_some(), "{id} given");
    let slot = game.project.db.slot_of(id).expect("a slot");
    *game.world.hero.equipment.slot_mut(slot) = stack;
    frames(game, 4);
}

#[test]
fn the_weapon_of_warning_and_the_gloves_of_thievery_help_their_wearer() {
    if !crate::common::start("spell_pieces::the_weapon_of_warning_and_the_gloves_of_thievery_help_their_wearer", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_warning");
    // (Worn and attuned in the save the room starts from: the fight begins as the game does.)
    let worn = r#", hero: (equipment: (weapon: Some((item: "weapon-of-warning", count: 1)), hands: Some((item: "gloves-of-thievery", count: 1))), attuned: ["weapon-of-warning"])"#;
    let mut game = room_prep(&tmp, "rogue", 5, &[], 300, |_| {}, worn, |_| {});
    // The weapon: Advantage on Initiative for its wearer (and the allies within 30 ft), said in the log.
    let l = log(&mut game);
    assert!(l.contains("Warned, advantage on Initiative: Alex"), "{l}");
    // The gloves: +5 to Sleight of Hand checks, in the roll's modifier; taken off, the 5 is gone.
    let with = game.world.check("sleight-of-hand", 10, rustpg_engine::srd::Mode::Normal, false).expect("a check").modifier;
    *game.world.hero.equipment.slot_mut(rustpg_engine::defs::EquipSlot::Hands) = None;
    frames(&mut game, 3);
    let without = game.world.check("sleight-of-hand", 10, rustpg_engine::srd::Mode::Normal, false).expect("a check").modifier;
    assert_eq!(with, without + 5, "with the gloves {with}, without {without}");
}

#[test]
fn the_energy_bow_shoots_force_without_arrows_and_the_hat_of_many_spells_tries_an_unknown_spell() {
    if !crate::common::start("spell_pieces::the_energy_bow_shoots_force_without_arrows_and_the_hat_of_many_spells_tries_an_unknown_spell", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pieces_bow_hat");
    let mut game = room_prep(&tmp, "wizard", 5, &["fire-bolt"], 300, |_| {}, "", |g| {
        wear(g, "energy-bow");
        wear(g, "hat-of-many-spells");
    });
    hold(&mut game, "RatA");
    my_turn(&mut game);
    assert_eq!(game.world.item_count("arrows"), 0, "no arrows");
    assert_eq!(game.turn_command("attack RatA"), "ok");
    frames(&mut game, 30);
    let l = log(&mut game);
    assert!(l.contains("Alex > Giant Rat"), "a shot at the rat: {l}");
    assert_eq!(game.world.item_count("arrows"), 0, "still no arrows");
    next_turn(&mut game);
    // The hat: a wizard spell the hero doesn't know, from the Cast window; the Arcana check comes first and a 3rd-level
    // slot is spent either way.
    let spent = game.world.hero.slots_spent[2];
    assert_eq!(game.turn_command("use hat-of-many-spells"), "ok");
    frames(&mut game, 2);
    let k = row_of(&mut game, "Fireball");
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 2);
    let r = game.turn_command("cast fireball 10 6");
    assert_eq!(r, "ok");
    frames(&mut game, 6);
    let l = log(&mut game);
    assert!(l.contains("Hat of Many Spells: Arcana ") && l.contains("/13 "), "{l}");
    assert_eq!(game.world.hero.slots_spent[2], spent + 1, "a 3rd-level slot: {l}");
}
