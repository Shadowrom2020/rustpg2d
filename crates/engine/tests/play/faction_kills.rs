//! What killing a faction's character costs the party (0.45): the standing with that faction falls by the project's *Standing
//! lost for a kill nobody saw* (1), by *Standing lost for a witnessed kill* (5) when another of the faction, awake and near, sees
//! who did it; one whose kills don't matter loses nothing, and at -100 nothing is said. Each case is a room of its own with a hero who hits hard and `V`, who dies of any hit; `W` watches, or can't.

use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::factions::{Attitude, Faction};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::conditions::Ongoing;
use rustpg_engine::srd::{Abilities, Condition, ConditionSpec, DamageType, StatBlock};

use crate::common::{field, frames, start, until, Scratch};
use crate::testroom::{open, press, put, run, FOE};

/// The factions of the tests, neutral to the hero's: V's and one more.
const REDS: &str = "t_reds";
const BLUES: &str = "t_blues";

/// The room (32 x 12, the hero at 4,6) with V at 5,6 and what `map` puts there; `project` changes the definitions last.
/// Characters: `t_victim` and `t_red` (reds, Hostile), `t_blue` (blues, Hostile), `t_loner` (no faction, dies of any hit).
fn room(tmp: &Scratch, victim: &str, map: impl FnOnce(&mut Map), project: impl FnOnce(&mut Project)) -> Game {
    let mut game = open(
        tmp,
        "killroom",
        32,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, victim, "V", 5, 6);
            map(m);
        },
        |p| {
            for id in [REDS, BLUES] {
                p.config.factions.list.push(Faction { id: id.into(), name: id.trim_start_matches("t_").to_uppercase(), ..Default::default() });
            }
            let foe = p.db.characters.iter().find(|c| c.id == FOE).unwrap().clone();
            for (id, faction, hp) in [("t_victim", REDS, 1), ("t_red", REDS, 5000), ("t_blue", BLUES, 5000), ("t_loner", "", 1)] {
                let mut c = foe.clone();
                (c.id, c.faction, c.behavior) = (id.into(), faction.into(), Behavior::Static);
                if faction.is_empty() {
                    c.race.clear();
                }
                // (They stay where they are put, and the hero begins.)
                let s = c.stats.as_mut().unwrap();
                (s.hp, s.speed_ft, s.initiative) = (hp, 1, Some(-60));
                p.db.characters.push(c);
            }
            let hero = p.config.player.clone();
            let c = p.db.characters.iter_mut().find(|c| c.id == hero).unwrap();
            c.stats = Some(StatBlock { abilities: Abilities([30, 30, 10, 10, 10, 10]), hp: 1000, ..Default::default() });
            project(p);
        },
    );
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game
}

/// The standing with `faction` as `factions=` says it.
fn standing(g: &Game, faction: &str) -> i32 {
    let s = g.status();
    s.split(&format!("{faction}:")).nth(1).and_then(|x| x.split([' ', ']']).next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no {faction} in {s}"))
}

fn whose(g: &Game) -> String {
    field(g, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

fn turn_of(g: &mut Game, who: &str) {
    for _ in 0..40 {
        assert!(until(g, 4000, |g| g.party_turn() && field(g, "react") == "-"), "a turn the player plays: {}", g.status());
        if whose(g) == who {
            return;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    panic!("{who}'s turn: {}", g.status());
}

fn fight(g: &mut Game) {
    g.turn_command("fast on");
    g.turn_command("start");
    assert!(field(g, "combat") != "off", "a fight: {}", g.status());
}

fn log(g: &mut Game) -> String {
    g.turn_command("log 60")
}

/// `who` hits V on its turns until the player is asked how the last blow falls, and answers with row `answer` (0 = kill, 1 = knock out).
fn finish(g: &mut Game, who: &str, answer: usize) -> String {
    finish_foe(g, who, "V", answer)
}

fn finish_foe(g: &mut Game, who: &str, foe: &str, answer: usize) -> String {
    for _ in 0..12 {
        turn_of(g, who);
        assert_eq!(g.turn_command(&format!("attack {foe}")), "ok", "{}", g.status());
        frames(g, 5);
        if g.turn_command("menu").starts_with("finish[") {
            g.turn_command(&format!("pick {answer}"));
            let log = log(g);
            frames(g, 5);
            return log;
        }
        // (A one is a miss.)
        g.turn_command("end");
    }
    panic!("no hit in twelve: {}", log(g));
}

/// The hero kills V in a room with `map`, `script` run before the fight: the reds' standing after it.
fn killed(name: &str, map: impl FnOnce(&mut Map), project: impl FnOnce(&mut Project), script: &str) -> i32 {
    let tmp = Scratch::new(&format!("faction_kills_{name}"));
    let mut game = room(&tmp, "t_victim", map, project);
    let g = &mut game;
    assert_eq!((standing(g, REDS), standing(g, BLUES)), (0, 0));
    if !script.is_empty() {
        run(g, script, 5);
    }
    fight(g);
    let log = finish(g, "player", 0);
    assert!(field(g, "corpses").contains('V'), "V is dead: {}", field(g, "corpses"));
    assert_eq!(standing(g, BLUES), 0, "nobody else's business: {log}");
    let now = standing(g, REDS);
    assert_eq!(log.contains(&format!("Standing with REDS: {now}")), now != 0, "the log says it: {log}");
    // (The last foe's death takes the log away with the fight: a message says it too.)
    let last = field(g, "combat") == "off";
    assert_eq!(g.status().contains(&format!("\"Standing with REDS: {now}@")), last && now != 0, "a message when the fight is over (the status adds its height): {}", g.status());
    now
}

fn watcher(def: &'static str, x: i32, y: i32) -> impl FnOnce(&mut Map) {
    move |m| {
        put(m, EntityKind::Character, def, "W", x, y);
    }
}

#[test]
fn a_kill_costs_one_and_five_when_one_of_the_faction_sees_it() {
    if !start("faction_kills::a_kill_costs_one_and_five_when_one_of_the_faction_sees_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let nothing = |_: &mut Project| {};
    assert_eq!(killed("alone", |_| {}, nothing, ""), -1, "nobody there");
    assert_eq!(killed("seen", watcher("t_red", 9, 6), nothing, ""), -5, "one of them watches");
    assert_eq!(killed("other", watcher("t_blue", 9, 6), nothing, ""), -1, "another faction's");
    assert_eq!(killed("far", watcher("t_red", 19, 6), nothing, ""), -1, "14 tiles away");
    assert_eq!(killed("edge", watcher("t_red", 16, 6), nothing, ""), -5, "11 tiles away");
}

#[test]
fn who_cannot_see_the_killer_is_no_witness() {
    if !start("faction_kills::who_cannot_see_the_killer_is_no_witness", 640, 360, 1.0 / 20.0) {
        return;
    }
    let nothing = |_: &mut Project| {};
    assert_eq!(killed("blind", watcher("t_red", 9, 6), nothing, r#"apply_condition("W", "blinded", 0)"#), -1, "blind");
    assert_eq!(killed("asleep", watcher("t_red", 9, 6), nothing, r#"apply_condition("W", "unconscious", 0)"#), -1, "unconscious");
    assert_eq!(killed("invisible", watcher("t_red", 9, 6), nothing, r#"apply_condition("player", "invisible", 0)"#), -1, "an invisible killer");
    let wall = |m: &mut Map| {
        put(m, EntityKind::Character, "t_red", "W", 9, 6);
        for y in 0..12 {
            put(m, EntityKind::Prop, "t_wall", "", 7, y);
        }
    };
    let walls = |p: &mut Project| {
        let wall = rustpg_engine::defs::PropDef { id: "t_wall".into(), solid: true, hitbox: [32.0, 32.0], ..Default::default() };
        p.db.props.push(wall);
    };
    assert_eq!(killed("wall", wall, walls, ""), -1, "behind a wall");
}

#[test]
fn a_blow_from_hiding_has_no_witness() {
    if !start("faction_kills::a_blow_from_hiding_has_no_witness", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("faction_kills_hidden");
    let night = |m: &mut Map| {
        use rustpg_engine::map::{LightMode, MapLighting};
        m.lighting = MapLighting { mode: LightMode::Outdoor, darkness: 1.0, night_color: rustpg_engine::skin::SkinColor([0, 0, 0, 255]), ..m.lighting };
        put(m, EntityKind::Character, "t_red", "W", 9, 6);
    };
    let mut game = room(&tmp, "t_victim", night, |_| {});
    let g = &mut game;
    // By night, where they have no darkvision, the hero hides; it is day again when the blow falls.
    run(g, "set_hour(0.0)", 5);
    fight(g);
    let mut hid = false;
    for _ in 0..20 {
        turn_of(g, "player");
        g.turn_command("action hide");
        frames(g, 3);
        hid = log(g).rsplit(" | ").find(|l| l.contains("hide")).is_some_and(|l| l.ends_with(": hides"));
        if hid {
            break;
        }
        g.turn_command("end");
    }
    assert!(hid, "hidden: {}", log(g));
    g.turn_command("end");
    run(g, "set_hour(12.0)", 5);
    turn_of(g, "player");
    assert_eq!(g.turn_command("attack V"), "ok");
    frames(g, 5);
    assert!(g.turn_command("menu").starts_with("finish["), "the first blow hits: {}", log(g));
    g.turn_command("pick 0");
    frames(g, 5);
    assert_eq!(standing(g, REDS), -1, "{}", log(g));
}

#[test]
fn a_members_kill_counts_and_a_monsters_does_not() {
    if !start("faction_kills::a_members_kill_counts_and_a_monsters_does_not", 640, 360, 1.0 / 20.0) {
        return;
    }
    // A party member's blow, seen.
    let tmp = Scratch::new("faction_kills_member");
    let strong = |p: &mut Project| {
        let c = p.db.characters.iter_mut().find(|c| c.id == crate::testroom::FRIEND).unwrap();
        c.stats.as_mut().unwrap().abilities = Abilities([30; 6]);
    };
    let friend = |m: &mut Map| {
        put(m, EntityKind::Character, crate::testroom::FRIEND, "Anna", 5, 5);
        put(m, EntityKind::Character, "t_red", "W", 9, 6);
    };
    let mut game = room(&tmp, "t_victim", friend, strong);
    let g = &mut game;
    run(g, r#"follow("Anna")"#, 5);
    fight(g);
    finish(g, "Anna", 0);
    assert_eq!(standing(g, REDS), -5, "{}", log(g));

    // A monster of the blues, their enemy, kills V, who fights beside the hero.
    let tmp = Scratch::new("faction_kills_monster");
    let brute = |p: &mut Project| {
        p.config.factions.set_attitude(REDS, BLUES, Attitude::Hostile);
        p.db.characters.iter_mut().find(|c| c.id == "t_victim").unwrap().hostile = false;
        let mut c = p.db.characters.iter().find(|c| c.id == "t_blue").unwrap().clone();
        c.id = "t_brute".into();
        c.stats.as_mut().unwrap().abilities = Abilities([30, 1, 1, 1, 1, 1]);
        p.db.characters.push(c);
    };
    let mut game = room(&tmp, "t_victim", |m| { put(m, EntityKind::Character, "t_brute", "B", 6, 6); }, brute);
    let g = &mut game;
    run(g, r#"place("player", 4, 10)"#, 5);
    fight(g);
    for _ in 0..30 {
        if field(g, "corpses").contains('V') {
            break;
        }
        turn_of(g, "player");
        g.turn_command("end");
        frames(g, 2);
    }
    assert!(field(g, "corpses").contains('V'), "the brute killed V: {}", log(g));
    assert_eq!((standing(g, REDS), standing(g, BLUES)), (0, 0), "{}", log(g));
}

#[test]
fn a_burn_the_hero_gave_counts_as_the_heros_kill_and_a_scripts_damage_does_not() {
    if !start("faction_kills::a_burn_the_hero_gave_counts_as_the_heros_kill_and_a_scripts_damage_does_not", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("faction_kills_burn");
    let mut game = room(&tmp, "t_red", watcher("t_red", 9, 6), |p| {
        let c = p.db.items.iter_mut().find(|i| i.id == "handaxe").expect("the handaxe");
        c.weapon.as_mut().unwrap().effect = Some(ConditionSpec { ongoing: Some(Ongoing { dice: "3".into(), damage_type: Some(DamageType::Fire) }), ..ConditionSpec::new(Condition::Any, 600.0) });
    });
    let g = &mut game;
    run(g, r#"give_item("handaxe", 1); equip("player", "handaxe")"#, 5);
    fight(g);
    for _ in 0..12 {
        turn_of(g, "player");
        assert_eq!(g.turn_command("attack V strike"), "ok", "{}", g.status());
        frames(g, 5);
        if g.status().contains("3fire") {
            break;
        }
        g.turn_command("end");
    }
    assert!(g.status().contains("3fire"), "V burns: {}", g.status());
    // Nearly dead: the next round of the burn kills it, on its own turn.
    let hp: i32 = field(g, "foes").split("V:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).expect("V's hit points");
    run(g, &format!(r#"heal_character("V", {})"#, 2 - hp), 3);
    assert_eq!(standing(g, REDS), 0, "alive yet");
    g.turn_command("end");
    assert!(until(g, 2000, |g| field(g, "corpses").contains('V')), "the burn killed V: {}", log(g));
    assert_eq!(standing(g, REDS), -5, "{}", log(g));

    // A script's blast is nobody's doing.
    let tmp = Scratch::new("faction_kills_script");
    let mut game = room(&tmp, "t_victim", |_| {}, |_| {});
    let g = &mut game;
    run(g, "damage_around(50, 3)", 10);
    assert!(field(g, "corpses").contains('V'), "{}", g.status());
    assert_eq!(standing(g, REDS), 0);
}

#[test]
fn settings_a_knock_out_hostility_and_no_faction() {
    if !start("faction_kills::settings_a_knock_out_hostility_and_no_faction", 640, 360, 1.0 / 20.0) {
        return;
    }
    let none = |p: &mut Project| (p.config.kill_standing, p.config.kill_standing_seen) = (0, 0);
    assert_eq!(killed("off", watcher("t_red", 9, 6), none, ""), 0, "0 and 0: no loss");
    let own = |p: &mut Project| (p.config.kill_standing, p.config.kill_standing_seen) = (3, 7);
    assert_eq!(killed("own", watcher("t_red", 9, 6), own, ""), -7, "the project's own number");

    // Knocked out: nothing is lost.
    let tmp = Scratch::new("faction_kills_knocked");
    let mut game = room(&tmp, "t_victim", watcher("t_red", 9, 6), |_| {});
    let g = &mut game;
    fight(g);
    finish(g, "player", 1);
    assert!(field(g, "knocked_out").contains('V'), "{}", g.status());
    assert_eq!(standing(g, REDS), 0);

    // No faction: no standing changes.
    let tmp = Scratch::new("faction_kills_loner");
    let mut game = room(&tmp, "t_loner", watcher("t_red", 9, 6), |_| {});
    let g = &mut game;
    let before = field(g, "factions");
    fight(g);
    let log = finish(g, "player", 0);
    assert!(field(g, "corpses").contains('V') && !log.contains("Standing with"), "{log}");
    assert_eq!(field(g, "factions"), before);

    // From -16 a witnessed kill makes the faction hostile: one of it that let the hero be takes up the fight.
    let tmp = Scratch::new("faction_kills_hostile");
    let calm = |p: &mut Project| {
        let mut c = p.db.characters.iter().find(|c| c.id == "t_red").unwrap().clone();
        (c.id, c.hostile) = ("t_calm".into(), false);
        p.db.characters.push(c);
    };
    let mut game = room(&tmp, "t_victim", watcher("t_calm", 9, 6), calm);
    let g = &mut game;
    run(g, &format!("change_standing(\"{REDS}\", -16)"), 5);
    assert!(!field(g, "foes").contains("W:"), "calm: {}", field(g, "foes"));
    fight(g);
    finish(g, "player", 0);
    assert_eq!(standing(g, REDS), -21);
    frames(g, 40);
    assert!(field(g, "foes").contains("W:"), "hostile now: {}", field(g, "foes"));

    press(g, KeyCode::Escape);
}

#[test]
fn hostile_factions_lose_down_to_the_lowest_and_one_whose_kills_dont_matter_nothing() {
    if !start("faction_kills::hostile_factions_lose_down_to_the_lowest_and_one_whose_kills_dont_matter_nothing", 640, 360, 1.0 / 20.0) {
        return;
    }
    // The faction's own switch: nothing lost, nothing said (`killed` looks).
    let free = |p: &mut Project| p.config.factions.list.iter_mut().find(|f| f.id == REDS).unwrap().kills_dont_matter = true;
    assert_eq!(killed("free", watcher("t_red", 9, 6), free, ""), 0, "kills don't matter");

    // Two witnessed kills one after the other, from a standing: what each leaves, and the lines the log has by then.
    let two = |from: i32| {
        let tmp = Scratch::new(&format!("faction_kills_from{from}"));
        let mut game = room(
            &tmp,
            "t_victim",
            |m| {
                put(m, EntityKind::Character, "t_red", "W", 9, 6);
                put(m, EntityKind::Character, "t_victim", "V2", 4, 5);
            },
            |_| {},
        );
        let g = &mut game;
        run(g, &format!("change_standing(\"{REDS}\", {from})"), 5);
        fight(g);
        let said = |l: &str| l.matches("Standing with REDS: ").count();
        let first = finish(g, "player", 0);
        let a = (standing(g, REDS), said(&first));
        if from == -98 {
            assert!(first.contains("Standing with REDS: -2"), "what was really lost: {first}");
        }
        // (One action a turn.)
        g.turn_command("end");
        let second = finish_foe(g, "player", "V2", 0);
        assert!(field(g, "corpses").contains("V2"), "{}", field(g, "corpses"));
        assert!(!g.status().contains("\"Standing with"), "no message either: {}", g.status());
        [a, (standing(g, REDS), said(&second))]
    };
    assert_eq!(two(-50), [(-55, 1), (-60, 2)], "hostile already: it counts all the same");
    assert_eq!(two(-98), [(-100, 1), (-100, 1)], "to the bottom, then nothing more and no line");
    assert_eq!(two(-100), [(-100, 0), (-100, 0)], "at the bottom");
}
