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
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room: the hero at 3,6, a goblin beside them at 4,6, two giant rats at 10,6 and 10,7; the hero a `class`
/// of level `level` with `spells` known and prepared, hit points to spare; the goblin with 300 hit points, the rats
/// with `hp`.
fn room(tmp: &Scratch, class: &str, level: u32, spells: &[&str], hp: i32) -> Game {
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
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"spellroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "goblin" || c.id == "giant-rat") {
        let s = c.stats.get_or_insert_with(StatBlock::default);
        s.abilities = Abilities([1; 6]);
        s.ac = 1;
        s.hp = if c.id == "goblin" { 300 } else { hp };
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "spellroom" && !g.fading()), "the test room: {}", game.status());
    game.world.class = Some(HeroClass { class: class.into(), ..Default::default() });
    game.world.more_classes.clear();
    game.world.level = level;
    // (STR 16, INT, WIS and CHA 20: a spell save DC the foes' 1s never meet; CON 30 keeps concentration.)
    game.world.abilities = Abilities([16, 12, 30, 20, 20, 20]);
    game.world.slots_spent = [0; 9];
    game.world.spells = spells.iter().map(|s| s.to_string()).collect();
    game.world.prepared = spells.iter().map(|s| s.to_string()).collect();
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    game.console_command(r#"give_item("component-pouch", 1)"#);
    frames(&mut game, 3);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    game
}

/// Plays on until it is the hero's turn (the foes' AI plays theirs).
fn my_turn(game: &mut Game) {
    assert!(until(game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-"), "the hero's turn: {}", field(game, "combat"));
}

/// The hero ends the turn and the next one comes.
fn next_turn(game: &mut Game) {
    assert_eq!(game.turn_command("end"), "ok");
    frames(game, 2);
    my_turn(game);
}

fn log(game: &mut Game) -> String {
    game.turn_command("log 40")
}

/// The status's `npc_effects=[…]` whole (its entries hold spaces).
fn npc_effects(game: &Game) -> String {
    let status = game.status();
    let at = status.find("npc_effects=[").map(|i| i + "npc_effects=[".len()).unwrap_or(status.len());
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// The rows of the open fight menu (`turn menu`: `kind[0:label | >1:label…]`).
fn menu_rows(game: &mut Game) -> Vec<String> {
    let menu = game.turn_command("menu");
    menu.trim_start_matches(|c: char| c != '[').trim_matches(|c| c == '[' || c == ']').split(" | ").map(|r| r.trim_start_matches('>').to_string()).collect()
}

/// The number of the menu's row holding `what`.
fn row_of(game: &mut Game, what: &str) -> usize {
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
    game.world.slots_spent = [0; 9];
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
    next_turn(&mut game);
    // The trip asks where to go in the Cast window, and the party goes: the fight is left behind.
    assert_eq!(game.turn_command("cast trip"), "ok");
    frames(&mut game, 2);
    assert!(game.turn_command("menu").starts_with("place["), "{}", game.turn_command("menu"));
    let k = row_of(&mut game, "The harbour");
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    assert!(until(&mut game, 600, |g| field(g, "map") == "harbour" && !g.fading()), "in the harbour: {}", game.status());
    assert_eq!(field(&game, "combat"), "off");
    // Outside the fight Word of Recall asks for its mode in the action bar's list, and takes the hero back to the
    // marked spot.
    game.world.slots_spent = [0; 9];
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
