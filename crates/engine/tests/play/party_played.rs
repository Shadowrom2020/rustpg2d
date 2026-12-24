//! Every party member played by the player in a fight (0.44, *All four played in fights*), on a scratch copy of the
//! example in a test room: the hero and three members (Kit a fighter, Lin a wizard, Max a fighter of level 2) against
//! a goblin that can't hurt anyone much. Each member's turn is played by commands: Kit walks up and attacks, Lin casts
//! Magic Missile with a spell slot at the goblin, Max dodges, uses Action Surge and drinks the potion from his own bag
//! through his window, which the Character key opens on his turn (the hero's potion stays where it is; `turn use` is
//! `party_fights.rs`'s). On a member's turn the camera follows that member and the foes are seen through its eyes
//! (the hero is blinded: the goblin is unseen on the hero's turns, seen on the members'); after the fight the camera
//! is back on the hero.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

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

/// The `companions=` field whole (`["kit:40/40@4,5", "lin:…"]`).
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

/// The test room: the hero (a fighter of level 3) at 3,6, Kit, Lin and Max (the definition `guard_f`) beside them, all
/// three joined; the goblin `Gob` at 9,6 (every ability 1, AC 1, 300 hit points).
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("playedroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, (x, y)) in [("guard_f", "kit", (4, 4)), ("guard_f", "lin", (4, 8)), ("guard_f", "max", (2, 7)), ("goblin", "Gob", (9, 6))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/playedroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, flags: [], vars: {{}}, entities: {{}}, fired: [], current_map: \"playedroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.progression.enabled = false;
    for c in project.db.characters.iter_mut() {
        if c.id == "goblin" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
        } else if c.id == "guard_f" {
            c.stats.get_or_insert_with(StatBlock::default).hp = 40;
            // (Nothing of their own on joining or being talked to.)
            c.triggers.clear();
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "playedroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 3;
    game.world.hero_own.max_hp = 200;
    game.world.hero.hp = Some(200);
    for who in ["kit", "lin", "max"] {
        game.console_command(&format!(r#"follow("{who}")"#));
        frames(&mut game, 3);
    }
    let party = companions(&game);
    assert!(party.contains("kit:") && party.contains("lin:") && party.contains("max:"), "all three follow: {party}");
    // Their classes: Kit a fighter (1), Lin a wizard (3) with Magic Missile, Max a fighter (2: Action Surge).
    for c in game.world.companions.iter_mut() {
        let (class, level) = match c.name.as_str() {
            "lin" => ("wizard", 3),
            "max" => ("fighter", 2),
            _ => ("fighter", 1),
        };
        c.sheet.class = Some(HeroClass { class: class.into(), ..Default::default() });
        c.sheet.level = level;
        if c.name == "lin" {
            c.sheet.spells = ["magic-missile".to_string()].into();
            c.sheet.prepared = vec!["magic-missile".into()];
            c.sheet.slots_spent = [0; 9];
        }
    }
    // A potion each for the hero and Max (his in his own bag), and a pouch for Lin's spells.
    game.console_command(r#"give_item("potion", 1)"#);
    game.console_command(r#"give_item_to("max", "potion", 1)"#);
    game.console_command(r#"give_item_to("lin", "component-pouch", 1)"#);
    frames(&mut game, 3);
    // Max is hurt (the potion has something to heal), the hero blinded (the goblin unseen through the hero's eyes).
    game.console_command(r#"heal_character("max", -20)"#);
    game.console_command(r#"apply_condition("player", "blinded", 6000)"#);
    frames(&mut game, 3);
    game
}

fn member_hp(game: &Game, name: &str) -> i32 {
    let c = companions(game);
    c.split(&format!("{name}:")).nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{name}'s hit points: {c}"))
}

#[test]
fn every_member_is_played_by_the_player_and_the_camera_follows() {
    if !crate::common::start("party_played::every_member_is_played_by_the_player_and_the_camera_follows", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_played");
    let mut game = room(&tmp);
    let hero_potions = game.world.item_count("potion");
    assert_eq!(hero_potions, 1, "the hero's potion");
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| combat(g) != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let c = combat(&game);
    for name in ["player", "kit", "lin", "max"] {
        assert!(c.contains(&format!("+{name}")), "{name} fights on the party's side: {c}");
    }
    let mut done: Vec<String> = Vec::new();
    for _ in 0..12 {
        assert!(until(&mut game, 6000, |g| g.party_turn()), "a turn the player plays: {}", game.status());
        let who = whose_turn(&game);
        if who == "player" {
            assert!(game.heros_turn(), "the hero's turn: {}", combat(&game));
            assert!(until(&mut game, 100, |g| field(g, "camera") == "player"), "the camera on the hero: {}", field(&game, "camera"));
            assert!(field(&game, "sight").contains("Gob:unseen:blind"), "the blinded hero doesn't see the goblin: {}", field(&game, "sight"));
            assert_eq!(game.turn_command("end"), "ok");
            frames(&mut game, 2);
            continue;
        }
        assert!(!game.heros_turn(), "a member's turn is not the hero's: {}", combat(&game));
        assert!(!combat(&game).contains(":ai@"), "{who}'s turn isn't the AI's: {}", combat(&game));
        // The camera glides to the member and follows it; the goblin is seen through its eyes.
        assert!(until(&mut game, 100, |g| field(g, "camera") == format!("follow:{who}")), "the camera on {who}: {}", field(&game, "camera"));
        assert!(field(&game, "sight").contains("Gob:clear"), "{who} sees the goblin: {}", field(&game, "sight"));
        assert!(!game.turn_command("specs").is_empty(), "{who}'s attacks");
        match who.as_str() {
            "kit" if !done.contains(&who) => {
                let before = companions(&game);
                let said = game.turn_command("attack Gob");
                assert_eq!(said, "ok", "Kit walks up and attacks: {}", combat(&game));
                assert!(until(&mut game, 400, |g| g.party_turn()), "her walk and blow: {}", combat(&game));
                // (The blow lands once the walk up is over.)
                frames(&mut game, 6);
                let log = game.turn_command("log 4");
                assert!(log.contains("Gob"), "her attack in the log: {log}");
                assert_ne!(companions(&game), before, "she walked: {before}");
                assert!(combat(&game).contains(":-B"), "her action is spent: {}", combat(&game));
            }
            "lin" if !done.contains(&who) => {
                let gob = combat(&game).split("-Gob:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse::<i32>().ok()).expect("the goblin's hit points");
                assert_eq!(game.turn_command("cast magic-missile Gob slot 1"), "ok", "Lin's spell: {}", game.turn_command("log 4"));
                assert!(until(&mut game, 400, |g| g.party_turn()), "her spell lands: {}", combat(&game));
                let after = combat(&game).split("-Gob:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse::<i32>().ok()).expect("the goblin's hit points");
                assert!(after < gob, "Magic Missile hurt the goblin: {gob} -> {after} | {}", game.turn_command("log 6"));
                let lin = game.world.companions.iter().find(|c| c.name == "lin").expect("Lin");
                assert_eq!(lin.sheet.slots_spent[0], 1, "a level 1 slot of hers spent");
            }
            "max" if !done.contains(&who) => {
                // (Action Surge comes after the action: a Dodge first.)
                assert_eq!(game.turn_command("action dodge"), "ok", "Max dodges: {}", combat(&game));
                assert_eq!(game.turn_command("class action-surge"), "ok", "Max's Action Surge: {}", game.turn_command("log 4"));
                assert!(combat(&game).contains(":AB"), "a new action: {}", combat(&game));
                let hp = member_hp(&game, "max");
                // His window from the Character key (his own bag, not the hero's inventory): Enter on the potion.
                inject(&[], &[KeyCode::I]);
                frames(&mut game, 1);
                inject(&[], &[]);
                assert!(until(&mut game, 20, |g| field(g, "compwin").starts_with("max")), "his window: {}", field(&game, "compwin"));
                assert!(field(&game, "compwin").contains("potionx1"), "his potion in his bag: {}", field(&game, "compwin"));
                inject(&[], &[KeyCode::Enter]);
                frames(&mut game, 1);
                inject(&[], &[]);
                assert!(until(&mut game, 20, |g| field(g, "compwin") == "-"), "the window closes: {}", field(&game, "compwin"));
                // (Whom to heal, as the hero is asked: himself, the one hurt most.)
                assert_eq!(field(&game, "aim"), "heal:max", "{}", game.status());
                inject(&[], &[KeyCode::E]);
                frames(&mut game, 1);
                inject(&[], &[]);
                frames(&mut game, 4);
                let log = game.turn_command("log 4");
                assert!(log.contains("drinks Potion of Healing"), "the log says it: {log}");
                assert!(member_hp(&game, "max") > hp, "the potion healed him: {hp} -> {}", member_hp(&game, "max"));
                assert!(combat(&game).contains(":A-"), "his Bonus Action is spent, the action kept: {}", combat(&game));
                assert_eq!(game.turn_command("use potion"), "You don't have it", "the potion was his own and is gone");
                assert_eq!(game.world.item_count("potion"), hero_potions, "the hero's potion is untouched");
            }
            _ => {}
        }
        if !done.contains(&who) {
            done.push(who.clone());
        }
        assert_eq!(game.turn_command("end"), "ok", "{who} ends the turn");
        frames(&mut game, 2);
        if done.len() == 3 {
            break;
        }
    }
    assert_eq!(done.len(), 3, "each member had a turn: {done:?}");
    // The fight ends; the camera comes back to the hero.
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 2000, |g| combat(g) == "off"), "the fight is over: {}", game.status());
    assert!(until(&mut game, 200, |g| field(g, "camera") == "player"), "the camera is back on the hero: {}", field(&game, "camera"));
}
