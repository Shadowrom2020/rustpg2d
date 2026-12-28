//! What party members have and do beside the hero in a fight (0.44, *All four played in fights*), on a scratch copy
//! of the example in a test room: a member's reaction asks the player as the hero's does (Shield, answered no and
//! yes); a member's bow uses up its own arrows and refuses without; a dragonborn member breathes; a druid member takes
//! a beast's shape, attacks in it, turns back, is saved and loaded in it, and the shape ends outside the fight when
//! its time is over; a member told to stay far away joins the hero's fight and walks towards it on its turn.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::StatBlock;

use crate::common::{example_copy, field, frames, until, Scratch};

/// The `combat=` field whole (it holds spaces).
fn combat(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" combat=").expect("combat=");
    let rest = &status[at + 8..];
    if rest.starts_with("off") {
        return "off".into();
    }
    rest[..rest.find(']').map_or(rest.len(), |k| k + 1)].to_string()
}

/// The `companions=` field whole.
fn companions(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" companions=").expect("companions=");
    let rest = &status[at + 12..];
    rest[..rest.find(']').map_or(rest.len(), |k| k + 1)].to_string()
}

/// Whose turn it is, from `combat=` (`ROUND:WHO:…`).
fn whose_turn(game: &Game) -> String {
    combat(game).split(':').nth(1).unwrap_or_default().to_string()
}

fn member_hp(game: &Game, name: &str) -> i32 {
    let c = companions(game);
    c.split(&format!("{name}:")).nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{name}'s hit points: {c}"))
}

/// The goblin's hit points from `combat=`.
fn goblin_hp(game: &Game) -> i32 {
    combat(game).split("-Gob:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("the goblin's hit points: {}", combat(game)))
}

/// The test room: the hero (a fighter of level 3, far from the goblin) at 3,6; the member `who` (the definition
/// `def`, joined; class and level as given) at 8,6, the goblin `Gob` (300 hit points) next to it at 9,6.
fn room(tmp: &Scratch, def: &str, who: &str, class: &str, level: u32, edit: impl FnOnce(&mut Project)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("memberroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (d, name, (x, y)) in [(def, who, (8, 6)), ("goblin", "Gob", (9, 6))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, d, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/memberroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"memberroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.progression.enabled = false;
    for c in project.db.characters.iter_mut() {
        if c.id == "goblin" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            s.hp = 300;
        } else if c.id == "guard_f" {
            // (Nothing of their own on joining or being talked to.)
            c.triggers.clear();
        }
    }
    edit(&mut project);
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "memberroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 3;
    game.world.person.own.max_hp = 200;
    game.world.hero.hp = Some(200);
    game.console_command(&format!(r#"follow("{who}")"#));
    frames(&mut game, 3);
    assert!(companions(&game).contains(&format!("{who}:")), "{who} follows: {}", companions(&game));
    for c in game.world.party.members.iter_mut() {
        c.sheet.class = Some(HeroClass { class: class.into(), ..Default::default() });
        c.sheet.level = level;
    }
    frames(&mut game, 2);
    game
}

/// Starts the fight (turns fast).
fn fight(game: &mut Game) {
    game.console_command("start_combat()");
    assert!(until(game, 600, |g| combat(g) != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
}

/// Ends turns the player plays until `who`'s comes (at most `n` turns).
fn until_turn_of(game: &mut Game, who: &str, n: usize) {
    for _ in 0..n {
        assert!(until(game, 6000, |g| g.party_turn()), "a turn the player plays: {}", game.status());
        if whose_turn(game) == who {
            return;
        }
        assert_eq!(game.turn_command("end"), "ok", "the turn ends: {}", combat(game));
        frames(game, 2);
    }
    panic!("{who}'s turn never came: {}", combat(game));
}

#[test]
fn a_members_reaction_asks_the_player() {
    if !crate::common::start("party_members::a_members_reaction_asks_the_player", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_react");
    let mut game = room(&tmp, "guard_f", "lin", "wizard", 3, |_| {});
    for c in game.world.party.members.iter_mut() {
        c.sheet.spells = ["shield".to_string()].into();
        c.sheet.prepared = vec!["shield".into()];
        c.sheet.slots_spent = [0; 9];
    }
    game.console_command(r#"give_item_to("lin", "component-pouch", 1)"#);
    frames(&mut game, 2);
    // The goblin hits Lin when its d20 is 3 or more, and Shield's +5 then turns a quarter of its hits into misses; a
    // point of damage a hit.
    let ac: i32 = game.status().split("lin:class-wizard:").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit() && c != '/').next()).and_then(|s| s.split('/').nth(1)).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("Lin's AC: {}", game.status()));
    for c in game.project.db.characters.iter_mut().filter(|c| c.id == "goblin") {
        for a in c.stats.as_mut().unwrap().attacks.iter_mut() {
            (a.bonus, a.dice) = (ac - 3, "1".into());
        }
    }
    fight(&mut game);
    let slots = |g: &Game| g.world.party.members.iter().find(|c| c.name == "lin").expect("Lin").sheet.slots_spent[0];
    let mut answers = vec![("pass", 1usize), ("shield", 0usize)];
    for _ in 0..200 {
        // A reaction asked, or a turn the player plays.
        assert!(until(&mut game, 6000, |g| g.party_turn() || field(g, "react") != "-"), "a turn or a reaction: {}", game.status());
        let react = field(&game, "react");
        if react == "-" {
            assert_eq!(game.turn_command("end"), "ok", "the turn ends: {}", combat(&game));
            frames(&mut game, 2);
            continue;
        }
        // The member is asked, by name, as the hero is: Shield or no reaction.
        assert_eq!(react, "shield|pass@lin", "Lin's reaction is asked");
        assert!(game.turn_command("menu").starts_with("reaction[>0:Shield"), "the Reaction window: {}", game.turn_command("menu"));
        let (what, row) = answers.remove(0);
        let (hp, spent) = (member_hp(&game, "lin"), slots(&game));
        assert_eq!(game.turn_command(&format!("pick {row}")), "ok", "the answer {what}");
        assert!(until(&mut game, 400, |g| field(g, "react") == "-" && (g.party_turn() || whose_turn(g) == "Gob")), "the attack goes on: {}", game.status());
        frames(&mut game, 30);
        if what == "pass" {
            assert_eq!(slots(&game), spent, "no slot spent without a reaction");
            assert_eq!(member_hp(&game, "lin"), hp - 1, "the hit lands: {}", game.turn_command("log 6"));
        } else {
            assert_eq!(slots(&game), spent + 1, "Shield takes a level 1 slot of Lin's: {}", game.turn_command("log 6"));
            assert_eq!(member_hp(&game, "lin"), hp, "the hit misses: {}", game.turn_command("log 6"));
            assert!(game.turn_command("log 8").contains("Lin: Shield"), "the log says it: {}", game.turn_command("log 8"));
        }
        if answers.is_empty() {
            break;
        }
    }
    assert!(answers.is_empty(), "both answers were given: {answers:?}");
}

/// Arrows a member carries (its ammunition slot and bag).
fn arrows(game: &Game) -> u32 {
    game.world.party.members.iter().map(|c| c.sheet.equipment.ammo.iter().chain(c.sheet.inventory.slots.iter().flatten()).filter(|s| s.item == "arrows").map(|s| s.count).sum::<u32>()).sum()
}

#[test]
fn a_members_bow_uses_its_own_arrows_and_a_human_member_is_inspired() {
    if !crate::common::start("party_members::a_members_bow_uses_its_own_arrows_and_a_human_member_is_inspired", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_ammo");
    let mut game = room(&tmp, "guard_f", "kit", "fighter", 1, |_| {});
    // A human's Resourceful: Heroic Inspiration at a long rest, the member's own.
    assert!(!companions(&game).contains(":inspiration"), "none yet: {}", companions(&game));
    // (The goblin away while they sleep: nobody sleeps with enemies near.)
    game.console_command(r#"set_active("Gob", false)"#);
    frames(&mut game, 2);
    game.console_command("long_rest()");
    assert!(until(&mut game, 2000, |g| companions(g).contains("kit:") && companions(g).contains(":inspiration")), "Kit gains Heroic Inspiration at a long rest: {} {}", companions(&game), game.status());
    assert_eq!(field(&game, "inspiration"), "none", "the hero is no human here: {}", game.status());
    game.console_command(r#"set_active("Gob", true)"#);
    // Her longbow and two arrows in her own bag; the hero has a quiver of his own that she doesn't touch.
    game.console_command(r#"equip("kit", "longbow")"#);
    game.console_command(r#"give_item_to("kit", "arrows", 2)"#);
    game.console_command(r#"give_item("arrows", 5)"#);
    assert!(until(&mut game, 200, |g| arrows(g) == 2 && g.world.item_count("arrows") == 5), "two arrows in her bag: {}", arrows(&game));
    fight(&mut game);
    let mut shots = 0;
    for _ in 0..3 {
        until_turn_of(&mut game, "kit", 8);
        let gob = goblin_hp(&game);
        // (`strike`: the attack itself, whose answer says why not; a plain `attack` would walk up first.)
        let said = game.turn_command("attack Gob strike");
        if shots == 2 {
            assert_eq!(said, "Out of ammunition", "no arrow left: {}", game.turn_command("log 4"));
            assert!(!combat(&game).contains(":-B") || combat(&game).contains(":AB"), "nothing spent: {}", combat(&game));
            break;
        }
        assert_eq!(said, "ok", "Kit shoots: {}", game.turn_command("log 4"));
        shots += 1;
        assert!(until(&mut game, 400, |g| g.party_turn()), "her shot lands: {}", combat(&game));
        frames(&mut game, 6);
        assert_eq!(arrows(&game), 2 - shots, "an arrow of hers used up: {}", game.turn_command("log 4"));
        assert!(game.turn_command("log 4").contains("Gob"), "she shot at the goblin: {} (goblin {gob} -> {})", game.turn_command("log 4"), goblin_hp(&game));
        assert_eq!(game.turn_command("end"), "ok");
        frames(&mut game, 2);
    }
    assert_eq!(shots, 2, "two shots");
    assert_eq!(game.world.item_count("arrows"), 5, "the hero's arrows are untouched");
}

#[test]
fn a_member_throws_a_flask_of_alchemists_fire() {
    if !crate::common::start("party_members::a_member_throws_a_flask_of_alchemists_fire", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_flask");
    let mut game = room(&tmp, "guard_f", "kit", "fighter", 1, |p| {
        let goblin = p.db.characters.iter_mut().find(|c| c.id == "goblin").unwrap().stats.as_mut().unwrap();
        (goblin.ac, goblin.abilities) = (1, rustpg_engine::srd::Abilities([1; 6]));
    });
    fight(&mut game);
    until_turn_of(&mut game, "kit", 8);
    // (Drawing it is the turn's free use of an object.)
    game.console_command(r#"equip("kit", "alchemists-fire-flask")"#);
    let held = |g: &Game| g.world.party.members[0].sheet.equipment.weapon.as_ref().map(|s| s.item.clone());
    assert!(until(&mut game, 60, |g| held(g).as_deref() == Some("alchemists-fire-flask")), "{:?} {}", held(&game), game.status());
    // A plain attack throws it, and it is gone; what it hits saves with Dexterity.
    assert_eq!(game.turn_command("attack Gob"), "ok", "{}", game.turn_command("log 6"));
    frames(&mut game, 6);
    let log = game.turn_command("log 8");
    assert!(log.contains("throws the"), "{log}");
    assert!(log.contains("DEX") || log.contains("miss"), "{log}");
    assert!(game.world.party.members[0].sheet.equipment.weapon.is_none(), "it shattered: {log}");
}

#[test]
fn a_member_throws_holy_water_at_the_undead() {
    if !crate::common::start("party_members::a_member_throws_holy_water_at_the_undead", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (kind, harmed) in [("undead", true), ("humanoid", false)] {
        let tmp = Scratch::new("party_members_holy");
        let mut game = room(&tmp, "guard_f", "kit", "fighter", 1, |p| {
            let goblin = p.db.characters.iter_mut().find(|c| c.id == "goblin").unwrap().stats.as_mut().unwrap();
            (goblin.ac, goblin.abilities, goblin.creature_type) = (1, rustpg_engine::srd::Abilities([1; 6]), kind.into());
            goblin.attacks.clear();
        });
        fight(&mut game);
        let held = |g: &Game| g.world.party.members[0].sheet.equipment.weapon.as_ref().map(|s| s.item.clone());
        let mut hits = 0;
        for _ in 0..4 {
            until_turn_of(&mut game, "kit", 8);
            game.console_command(r#"equip("kit", "holy-water-flask")"#);
            assert!(until(&mut game, 60, |g| held(g).as_deref() == Some("holy-water-flask")), "{:?} {}", held(&game), game.status());
            let before = goblin_hp(&game);
            assert_eq!(game.turn_command("attack Gob"), "ok", "{}", game.turn_command("log 6"));
            frames(&mut game, 6);
            let (log, dealt) = (game.turn_command("log 3"), before - goblin_hp(&game));
            assert!(held(&game).is_none(), "it shattered: {log}");
            if !log.contains("miss") {
                hits += 1;
                assert_eq!((log.contains("DEX"), log.contains("no effect"), dealt > 0), (harmed, !harmed, harmed), "{kind} {dealt} {log}");
            }
            assert_eq!(game.turn_command("end"), "ok");
            frames(&mut game, 2);
        }
        assert!(hits > 0, "{kind}: {}", game.turn_command("log 40"));
    }
}

#[test]
fn a_dragonborn_member_breathes() {
    if !crate::common::start("party_members::a_dragonborn_member_breathes", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_breath");
    // A dragonborn guard (a copy of the guard of another race).
    let mut game = room(&tmp, "drake_f", "dax", "fighter", 1, |p| {
        let mut d = p.db.character("guard_f").cloned().unwrap();
        (d.id, d.race) = ("drake_f".into(), "dragonborn".into());
        p.db.characters.push(d);
    });
    for c in game.world.party.members.iter_mut() {
        c.sheet.class.as_mut().unwrap().picks.insert("draconic-ancestry".into(), vec!["draconic-ancestry-red".into()]);
    }
    frames(&mut game, 2);
    // Its race's traits as the hero's: darkvision and fire resistance on its stat block, Breath Weapon among its actions.
    assert!(game.status().contains("dax:class-fighter:"), "its class's block: {}", game.status());
    fight(&mut game);
    until_turn_of(&mut game, "dax", 8);
    let gob = goblin_hp(&game);
    let said = game.turn_command("class breath-weapon 9 6");
    assert_eq!(said, "ok", "Dax breathes: {}", game.turn_command("log 4"));
    assert!(until(&mut game, 400, |g| g.party_turn()), "the breath lands: {}", combat(&game));
    frames(&mut game, 6);
    let log = game.turn_command("log 6");
    assert!(log.contains("Breath Weapon"), "the log says it: {log}");
    assert!(goblin_hp(&game) < gob, "the goblin is burnt: {gob} -> {} | {log}", goblin_hp(&game));
    assert!(field(&game, "resources").contains("breath-weapon:1/2") || game.status().contains("breath-weapon:1/2"), "a use of its own spent: {}", game.status());
}

/// The `shape=` field.
fn shapes(game: &Game) -> String {
    field(game, "shape")
}

#[test]
fn a_druid_member_takes_a_beasts_shape() {
    if !crate::common::start("party_members::a_druid_member_takes_a_beasts_shape", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_shape");
    let mut game = room(&tmp, "guard_f", "dru", "druid", 2, |_| {});
    game.world.story.bestiary.insert("wolf".into(), 1);
    let own_max = member_hp(&game, "dru");
    fight(&mut game);
    // Its turn: Wild Shape (a bonus action) opens the beasts the party knows; the wolf.
    until_turn_of(&mut game, "dru", 8);
    assert!(game.status().contains(":spear@"), "its spear in hand: {}", game.status());
    assert_eq!(game.turn_command("class wild-shape"), "ok", "Wild Shape: {}", game.turn_command("log 4"));
    let menu = game.turn_command("menu");
    assert!(menu.starts_with("shape[") && menu.contains("Wolf"), "the beasts: {menu}");
    let k = menu.trim_start_matches("shape[").split(" | ").position(|r| r.contains("Wolf")).unwrap();
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 3);
    assert!(shapes(&game).starts_with(&format!("dru>wolf:{own_max}/{own_max}:")), "Dru is a wolf on its own hit points: {}", shapes(&game));
    assert!(whose_turn(&game) == "dru" && combat(&game).contains(":A-"), "the same turn, its bonus action spent: {}", combat(&game));
    assert!(!game.status().contains(":spear@"), "a wolf holds no spear: {}", game.status());
    // It plays as the wolf: the wolf's bite.
    let specs = game.turn_command("specs");
    assert!(specs.starts_with("Bite:"), "the wolf's attack: {specs}");
    let gob = goblin_hp(&game);
    assert_eq!(game.turn_command("attack Gob strike"), "ok", "the bite: {}", game.turn_command("log 4"));
    assert!(until(&mut game, 400, |g| g.party_turn()), "the bite lands: {}", combat(&game));
    frames(&mut game, 6);
    assert!(game.turn_command("log 3").contains("(Bite)"), "it bit: {} (goblin {gob} -> {})", game.turn_command("log 3"), goblin_hp(&game));
    assert_eq!(game.turn_command("end"), "ok");
    frames(&mut game, 2);
    // Next turn: back in its own shape by choice (a bonus action, no use spent).
    until_turn_of(&mut game, "dru", 8);
    assert!(shapes(&game).contains("dru>wolf"), "still a wolf: {}", shapes(&game));
    assert_eq!(game.turn_command("class wild-shape"), "ok", "back: {}", game.turn_command("log 4"));
    frames(&mut game, 2);
    assert!(!shapes(&game).contains("dru>"), "itself again: {}", shapes(&game));
    assert!(game.turn_command("specs").starts_with("Spear:"), "its spear again: {}", game.turn_command("specs"));
    assert_eq!(game.turn_command("end"), "ok");
    frames(&mut game, 2);
    // The next turn a wolf again (its second use), then the fight is over: the shape goes on outside it.
    until_turn_of(&mut game, "dru", 8);
    assert_eq!(game.turn_command("class wild-shape"), "ok");
    let menu = game.turn_command("menu");
    let k = menu.trim_start_matches("shape[").split(" | ").position(|r| r.contains("Wolf")).unwrap();
    assert_eq!(game.turn_command(&format!("pick {k}")), "ok");
    frames(&mut game, 2);
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 2000, |g| combat(g) == "off"), "the fight is over: {}", game.status());
    assert!(shapes(&game).contains("dru>wolf"), "a wolf after the fight: {}", shapes(&game));
    // Saved and loaded in the shape: the same party member, still a wolf.
    game.save_game("wolf").expect("saved");
    game.load_game("wolf").expect("loaded");
    assert!(until(&mut game, 400, |g| field(g, "map") == "memberroom" && !g.fading() && companions(g).contains("dru:")), "loaded: {}", game.status());
    assert!(shapes(&game).contains("dru>wolf"), "a wolf after loading: {}", shapes(&game));
    assert!(companions(&game).contains("dru:"), "still in the party: {}", companions(&game));
    // Leaving the party in the shape: itself again first.
    game.console_command(r#"leave_party("dru")"#);
    assert!(until(&mut game, 100, |g| !companions(g).contains("dru:")), "Dru left: {}", companions(&game));
    assert!(!shapes(&game).contains("dru>") && !shapes(&game).contains(">wolf"), "no wolf left behind: {}", shapes(&game));
    assert!(game.world.party.members.is_empty(), "no member's shape kept");
    // Joined again and a wolf for a little longer: its time runs outside fights; once it is over, itself again.
    game.console_command(r#"follow("dru")"#);
    assert!(until(&mut game, 100, |g| companions(g).contains("dru:")), "Dru follows again: {}", companions(&game));
    for c in game.world.party.members.iter_mut() {
        c.sheet.shape = Some(rustpg_engine::state::HeroShape { form: "wolf".into(), source: "wild-shape".into(), seconds: 1.0, ..Default::default() });
    }
    frames(&mut game, 2);
    assert!(shapes(&game).contains("dru>wolf"), "a wolf for a second: {}", shapes(&game));
    assert!(until(&mut game, 100, |g| !shapes(g).contains("dru>")), "the shape ends with its time: {}", shapes(&game));
}

#[test]
fn a_member_far_away_told_to_stay_joins_the_fight() {
    if !crate::common::start("party_members::a_member_far_away_told_to_stay_joins_the_fight", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_members_far");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    // A long field: the hero at 3,6 and the goblin beside them at 5,6; Lin 33 tiles away at 36,6.
    let mut m = Map::new("farroom", 44, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (44.0 * 32.0, 12.0 * 32.0), grass);
    for (d, name, (x, y)) in [("guard_f", "lin", (36, 6)), ("goblin", "Gob", (5, 6))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, d, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/farroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"farroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.progression.enabled = false;
    for c in project.db.characters.iter_mut() {
        if c.id == "goblin" {
            c.stats.get_or_insert_with(StatBlock::default).hp = 300;
        } else if c.id == "guard_f" {
            c.triggers.clear();
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "farroom" && !g.fading()), "the field: {}", game.status());
    game.world.person.own.max_hp = 200;
    game.world.hero.hp = Some(200);
    // Lin joins and is told to stay where she is, far from the hero.
    game.console_command(r#"follow("lin"); order("lin", "stay")"#);
    assert!(until(&mut game, 50, |g| companions(g).contains(":stay")), "Lin stays: {}", companions(&game));
    let x_of = |g: &Game| -> i32 { companions(g).split('@').nth(1).and_then(|s| s.split(',').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("Lin's tile: {}", companions(g))) };
    let start = x_of(&game);
    assert!(start - 3 >= 30, "Lin is 30 tiles or more away: {}", companions(&game));
    // The hero's fight starts: Lin has her place in the order (her initiative rolled) though she is far.
    fight(&mut game);
    assert!(combat(&game).contains("lin:"), "Lin is in the fight: {}", combat(&game));
    // On her turn she walks towards it.
    until_turn_of(&mut game, "lin", 6);
    assert_eq!(game.turn_command(&format!("move {} 6", start - 4)), "ok", "Lin walks: {}", combat(&game));
    assert!(until(&mut game, 400, |g| x_of(g) == start - 4), "Lin came 4 tiles nearer: {}", companions(&game));
}
